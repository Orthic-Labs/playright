//! Stream desktop shell. `rightkit-tauri-shell` hosts the window (hardened webview, window state, single
//! instance, tray and menu hooks, the renderer log commands). `rightkit-job-queue` supervises the
//! `playright-engine` sidecar: restart budget, per-call deadline, no replay of a timed-out call. The product's
//! work lives in `crates/engine` behind the rightkit-job-queue contract. The data root comes from
//! `playright_protocol::app_data_root`, which goes through `rightkit_daemon::mode` (nothing in the environment
//! can move it in a release build). `services` registers the settings, legal-receipt, licence and HTTP owners under
//! the shell's host caller policy.

pub mod addon_config;
pub mod commands;
pub mod main_guard;
pub mod media_session;
mod mini;
pub mod player;
pub mod power;
pub mod services;
pub mod services_hub;
pub mod updates;
#[cfg(windows)]
pub mod video_surface;
pub mod window;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use playright_protocol::app_data_root;
use rightkit_child_process::{OwnedCommand, RestartMode, RestartPolicy};
use rightkit_crash::{install_process_hook, CrashConfig, ProcessKind, WindowErrorGate};
use rightkit_credentials::{Config, Namespace, Store};
use rightkit_device::{credentials::CredentialStore, DeviceService};
use rightkit_job_queue::{EngineSupervisor, Lifecycle, SupervisorConfig};
use rightkit_tauri_shell::crash_commands;
use rightkit_tauri_shell::idle::IdleOptions;
use rightkit_tauri_shell::logs_commands::{self, LogsConfig};
use rightkit_tauri_shell::Shell;
use serde_json::Value;
use tauri::{Listener, Manager};

/// Lock a mutex; a poisoned lock still holds consistent state for this app, so keep going with it.
pub(crate) fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Report a result this boundary cannot propagate (an event nobody listens to, a best-effort cleanup).
pub(crate) fn note<T, E: std::fmt::Display>(what: &str, result: Result<T, E>) {
    if let Err(e) = result {
        eprintln!("playright: {what}: {e}");
    }
}

/// Sidecar binary name: `bundle.externalBin` is `binaries/playright-engine`.
const ENGINE_BIN: &str = "playright-engine";

/// Engine launch for the supervisor. The engine resolves its own data root, so the shell passes nothing
/// app-specific in the environment. A call that outlives its deadline kills the engine and fails; it is
/// never replayed. Restarts are on demand, within 5 per minute.
pub fn engine_config(engine: PathBuf) -> Result<SupervisorConfig, String> {
    let restart = RestartPolicy::new(
        RestartMode::OnDemand,
        5,
        Duration::from_secs(60),
        Duration::from_millis(100),
        Duration::from_secs(2),
    )
    .map_err(|e| e.to_string())?;
    Ok(SupervisorConfig::new(ENGINE_BIN, move || {
        let mut command = OwnedCommand::new(&engine);
        command.command_mut().arg("--stdio");
        command.windows_hide();
        Ok(command)
    })
    .with_restart(restart)
    // Catalogue rows and unified search fan out to add-ons (at most 4 at a time, each bounded).
    .with_rpc_timeout(Duration::from_secs(60)))
}

/// Packaged: Tauri places `externalBin` next to the executable (triple suffix stripped). QA drives the installed app,
/// so there is no other engine location.
fn engine_path(app: &tauri::AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let name = if cfg!(windows) {
        "playright-engine.exe"
    } else {
        "playright-engine"
    };
    let exe_dir = std::env::current_exe()?
        .parent()
        .map(|p| p.to_path_buf())
        .ok_or("no exe dir")?;
    let packaged = exe_dir.join(name);
    if packaged.is_file() {
        return Ok(packaged);
    }
    Ok(app.path().resource_dir()?.join(name))
}

/// Keychain service for the device identity: the bundle identifier (`tauri.conf.json` `identifier`).
/// Frozen per app; changing it orphans the stored identity.
const DEVICE_SERVICE: &str = "com.orthiclabs.playright";
const DEVICE_ACCOUNT: &str = "device-id";

/// The app's credential store (namespace = bundle identifier): the device identity and the licence record.
fn credential_store() -> Result<Store, String> {
    let namespace = Namespace::new(DEVICE_SERVICE).map_err(|e| e.to_string())?;
    Ok(Store::open(Config::new(namespace)))
}

/// Device identity lives in the OS credential store through `rightkit-credentials` (adapted by
/// `rightkit-device`), so it survives profile wipes and is not a readable file. Read failures are errors,
/// never absence.
fn device_service(store: Store) -> Result<Arc<DeviceService<CredentialStore>>, String> {
    let store = CredentialStore::new(store, DEVICE_ACCOUNT).map_err(|e| e.to_string())?;
    Ok(Arc::new(DeviceService::new(store)))
}

#[tauri::command]
fn device_get_or_create(
    device: tauri::State<'_, Arc<DeviceService<CredentialStore>>>,
) -> Result<String, String> {
    device.get_or_create().map_err(|e| e.to_string())
}

/// Start the engine on demand on its first call so cold launch is not blocked and pure service watching does not
/// keep an unused engine process resident (plan RK14).
fn call_engine(engine: &EngineSupervisor, cmd: &str, input: Value) -> Result<Value, String> {
    if engine.lifecycle() == Lifecycle::Down {
        engine.start().map_err(|e| e.to_string())?;
    }
    engine.call(cmd, input).map_err(|e| e.to_string())
}

/// One engine call. The blocking supervisor call runs off the UI thread, so a slow command never
/// stalls the window.
#[tauri::command]
async fn engine_call(
    engine: tauri::State<'_, Arc<EngineSupervisor>>,
    cmd: String,
    input: Value,
) -> Result<Value, String> {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || call_engine(&engine, &cmd, input))
        .await
        .map_err(|e| e.to_string())?
}

/// One engine call from Rust (the shell's own needs: stream resolution, history, progress).
pub async fn engine_request(
    app: &tauri::AppHandle,
    cmd: &str,
    input: Value,
) -> Result<Value, String> {
    let engine = app
        .try_state::<Arc<EngineSupervisor>>()
        .ok_or("engine is not running")?
        .inner()
        .clone();
    let cmd = cmd.to_owned();
    tauri::async_runtime::spawn_blocking(move || call_engine(&engine, &cmd, input))
        .await
        .map_err(|e| e.to_string())?
}

/// Open an https link in the system browser through the shell's scheme-checked opener.
pub fn open_external(_app: &tauri::AppHandle, url: &str) -> Result<(), String> {
    rightkit_tauri_shell::opener::open_checked(&rightkit_tauri_shell::SystemOpener, url)
}

/// Tray: play/pause and stop for native playback, show, quit.
fn tray_spec() -> rightkit_tauri_shell::tray::TraySpec {
    use rightkit_tauri_shell::menu::MenuEntry;
    let item = |id: &str, label: &str| MenuEntry::Item {
        id: id.into(),
        label: label.into(),
        accelerator: None,
        enabled: true,
    };
    rightkit_tauri_shell::tray::TraySpec {
        tooltip: "Stream".into(),
        items: vec![
            item(TRAY_PLAY_PAUSE, "Play / Pause"),
            item(TRAY_STOP, "Stop playback"),
        ],
        show_label: "Show Stream".into(),
        quit_label: "Quit Stream".into(),
        ..Default::default()
    }
}

const TRAY_PLAY_PAUSE: &str = "playright.tray.play-pause";
const TRAY_STOP: &str = "playright.tray.stop";

fn on_tray(app: &tauri::AppHandle, payload: &str) {
    let Ok(v) = serde_json::from_str::<Value>(payload) else {
        return;
    };
    let Some(id) = v.get("id").and_then(Value::as_str) else {
        if v.get("kind").and_then(Value::as_str) == Some("click") {
            window::on_tray_click(app);
        }
        return;
    };
    match id {
        TRAY_PLAY_PAUSE => {
            if let Some(p) = app.try_state::<player::Player>() {
                note(
                    "tray play/pause",
                    p.control(player::ControlAction::TogglePause),
                );
            }
        }
        TRAY_STOP => {
            if let Some(p) = app.try_state::<player::Player>() {
                p.stop();
            }
        }
        _ => {}
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    // The release-or-test decision comes first (inside app_data_root), before any store, log or credential opens.
    let data_root = app_data_root()?;
    let crash = CrashConfig::new(
        "Stream",
        env!("CARGO_PKG_VERSION"),
        data_root.join("crashes"),
    );
    install_process_hook(ProcessKind::Window, crash.clone());
    // The shell plugin goes first so single-instance arbitration runs before any other plugin works.
    // The shell without its page-wide JS hardening and navigation policy, which main_guard applies
    // to the app's own page only (embedded service pages have their own origin policy).
    let shell_config = window::hooks(Shell::builder("playright"))
        .app_name("Stream")
        .frameless(true)
        .close_to_tray(true)
        .tray(tray_spec())
        .state_dir(data_root.join("shell"))
        .webview_idle_options(
            IdleOptions::default()
                .suspend_after(Duration::from_secs(5))
                .start_on_minimize(true),
        )
        .build();
    let shell = rightkit_tauri_shell::ShellPlugin::builder()
        .shell(shell_config)
        .without(rightkit_tauri_shell::Module::JsHardening)
        .without(rightkit_tauri_shell::Module::NavigationPolicy)
        .build();
    let builder = tauri::Builder::default()
        .plugin(shell)
        .plugin(main_guard::plugin());
    let store = credential_store()?;
    let device = device_service(store.clone())?;
    let license = services::license_setup(services::LICENSE.as_ref(), store, &data_root)
        .and_then(|setup| services::license_client(setup, device.clone()))?;
    #[cfg(target_os = "macos")]
    let builder = builder.on_web_content_process_terminate(|webview| {
        services_hub::Services::process_gone(webview.app_handle(), webview.label());
    });
    builder
        .plugin(rightkit_control::builder::<tauri::Wry>("playright").build())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_menu_event(|app, event| window::on_menu(app, event.id().as_ref()))
        .manage(device)
        .manage(media_session::MediaSession::default())
        .setup(move |app| {
            // Settings, legal receipt and licence, under one caller policy (main window only). Installed before
            // the log commands, which then ask the same policy.
            services::host_services(&data_root, license)?.install(app.handle())?;
            if let Some(http) = services::app_http(services::LICENSE.as_ref()) {
                app.manage(http);
            }
            let mut logs = LogsConfig::new(
                "Stream",
                env!("CARGO_PKG_VERSION"),
                data_root
                    .join("logs")
                    .join("rightkit-renderer.events.jsonl"),
            );
            logs.build = "release".into();
            logs_commands::install(app.handle(), logs)?;
            // Errors of the app's own page, in the same folder as the native reports. Nothing sends them anywhere.
            if !crash_commands::install(app.handle(), crash, WindowErrorGate::default()) {
                return Err("a crash sink is already installed".into());
            }
            let engine = EngineSupervisor::new(engine_config(engine_path(app.handle())?)?);
            app.manage(Arc::new(engine));
            // Service hub (G1 + G2), native player (G4 + G6), media keys and power.
            let services = services_hub::Services::new(app.handle(), &data_root)?;
            app.manage(addon_config::AddonConfig::new(
                app.handle(),
                &data_root,
                services.user_agent(),
            ));
            app.manage(services);
            app.manage(mini::Mini::new(&data_root));
            mini::listen(app.handle());
            app.manage(player::Player::new(app.handle(), &data_root));
            power::install(app.handle());
            updates::start(app.handle());
            services_hub::Services::start_eviction(app.handle().clone());
            services_hub::Services::start_memory_watch(app.handle().clone());
            let tray_app = app.handle().clone();
            app.listen_any(rightkit_tauri_shell::EVENT_TRAY, move |event| {
                on_tray(&tray_app, event.payload());
            });
            Ok(())
        })
        // The shell's handler! registers its own commands and, with the `logs` feature, rightkit_logs_write/collect/clear.
        .invoke_handler(rightkit_tauri_shell::handler![
            device_get_or_create,
            engine_call,
            commands::list_services,
            commands::service_states,
            commands::open_service,
            commands::show_home,
            commands::close_service,
            commands::service_action,
            commands::search_service,
            commands::open_externally,
            commands::open_blocked,
            commands::navigation_policy,
            commands::set_navigation_policy,
            commands::window_button,
            commands::pointer_at,
            commands::set_mini,
            commands::mini_has_shortcut,
            commands::reset_service_profile,
            commands::open_addon_config,
            commands::place_addon_config,
            commands::close_addon_config,
            commands::set_content_rect,
            commands::set_overlay,
            commands::player_play,
            commands::player_open_file,
            commands::player_control,
            commands::player_full_screen,
            commands::player_stop,
            commands::player_state,
            commands::player_set_rect,
            commands::stream_consent,
            commands::stream_consent_status,
            updates::update_status,
            updates::set_update_checks,
        ])
        .build(tauri::generate_context!())?
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen {
                has_visible_windows: false,
                ..
            } = event
            {
                // The shell answers this one itself when no service is open.
                window::on_reopen(app);
                return;
            }
            if let tauri::RunEvent::Exit = event {
                if let Some(p) = app.try_state::<player::Player>() {
                    p.shutdown();
                }
                if let Some(s) = app.try_state::<services_hub::Services>() {
                    s.close_all_now(app);
                }
                if let Some(engine) = app.try_state::<Arc<EngineSupervisor>>() {
                    engine.shutdown();
                }
            }
        });
    Ok(())
}
