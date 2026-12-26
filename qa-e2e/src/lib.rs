//! Stream's native QA helpers. Every journey drives the installed app through the owner door of its
//! rightkit-control service (ADR-0005): eyes (DOM, accessibility, screenshot) and hands (pointer, keys) only, no
//! script and no private command. State the window cannot show is read from the app's data folder, which
//! rightkit-qa's snapshot covers and restores.
pub mod shell;

use std::ops::{Deref, DerefMut};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use rightkit_qa::config::QaConfig;
use rightkit_qa::harness::{Harness, Scenario};
use rightkit_qa::owner::{ClickOpts, WaitState, WaitTarget};
use rightkit_qa::owner_launch::{OwnerLaunch, QuitReport, RunningApp};

pub use rightkit_qa::owner::{Locator, WaitSpec};

pub type Step<T> = Result<T, String>;

pub fn must<T, E: std::fmt::Display>(what: &str, result: Result<T, E>) -> Step<T> {
    result.map_err(|e| format!("{what}: {e}"))
}

pub fn check(outcome: Step<()>) {
    assert!(outcome.is_ok(), "{}", outcome.err().unwrap_or_default());
}

pub const UI: Duration = Duration::from_secs(30);

#[cfg(target_os = "macos")]
pub const PLATFORM: &str = "platform:darwin";
#[cfg(not(target_os = "macos"))]
pub const PLATFORM: &str = "platform:windows";

/// The app id the owner door reports (`rightkit_control::builder("playright")`).
const APP: &str = "playright";
const LOCK_FILE: &str = "playright-native-e2e.lock";
const ROOT: &str = "#root";
const POLL: u64 = 120;

/// The first-run setup screen.
pub const SETUP: &str = "[data-testid=\"onboarding\"]";
/// Its notice step, which links the licence and the notices.
pub const NOTICE_STEP: &str = "[data-testid=\"onboarding\"][data-step-id=\"notice\"]";
const NOTICE_LINKS: &str =
    "[data-testid=\"onboarding\"][data-step-id=\"notice\"] .rk-onboarding__notices button";
const NOTICE_TITLES: [&str; 3] = [
    "Apache License 2.0",
    "Stream Privacy Notice",
    "Stream Third-Party Notices",
];
/// Any form of accept step: the agreement gate, its parts, or something to tick on the notice step.
pub const ACCEPT_STEP: &str =
    "[data-testid=\"onboarding-legal\"], .rk-legal-gate__agree, .rk-legal-gate__checkbox-row, [data-testid=\"onboarding\"][data-step-id=\"notice\"] input";
pub const SETUP_FINISH: &str = "[data-testid=\"onboarding\"] footer button:last-child";
/// Home, the view the app opens on after setup.
pub const HOME: &str = "[data-testid=\"home\"]";
/// A title on one of Home's shelves.
pub const HOME_POSTER: &str = "[data-testid=\"home\"] .pr-section [data-testid=\"poster\"]";

pub const SERVICE_AREA: &str = "[data-testid=\"service-area\"]";
pub const SERVICE_FAILURE: &str = "[data-testid=\"service-area\"] [role=\"alert\"]";

pub fn repo_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .map_or(manifest.clone(), |p| p.to_path_buf())
}

fn qa_config() -> Step<QaConfig> {
    QaConfig::load(&repo_root().join("rightkit-qa.toml"))
        .map_err(|error| format!("load the QA config: {error:?}"))
}

/// Held by a journey that shares its target with another: two at once would both claim the one snapshot of the
/// person's data, and the second fails before it starts.
pub fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn harness() -> Step<Harness> {
    let harness = Harness::new(APP, repo_root())
        .map_err(|error| format!("the rightkit-qa harness: {error}"))?;
    let harness = if rightkit_qa::snapshot::require_armed().is_err() {
        let config = qa_config()?;
        let snapshot = config
            .require_snapshot()
            .map_err(|error| format!("the QA config declares no [snapshot]: {error}"))?;
        harness.with_snapshot(snapshot)
    } else {
        harness
    };
    Ok(harness.with_run_lock(
        std::env::temp_dir().join(LOCK_FILE),
        Duration::from_secs(60 * 60),
    ))
}

pub fn wait_until<T>(
    what: &str,
    timeout: Duration,
    mut probe: impl FnMut() -> Step<Option<T>>,
) -> Step<T> {
    let deadline = Instant::now() + timeout;
    let mut last = String::from("no reading");
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last = error,
        }
        if Instant::now() > deadline {
            return Err(format!("{what}: timed out after {timeout:?}; last: {last}"));
        }
        rightkit_qa::util::sleep_ms(POLL);
    }
}

/// The app's private data root, `<app folder>/data` (`playright_protocol::app_data_root`). On Windows the app keeps it
/// under `%LOCALAPPDATA%`, while the first folder the `[snapshot]` resolves is the Roaming one; the snapshot covers both.
pub fn data_root() -> Step<PathBuf> {
    let folder = qa_config()?
        .real_data_dir()
        .map_err(|error| format!("resolve the app's data folder: {error:?}"))?;
    #[cfg(windows)]
    let folder = rightkit_env::var_os("LOCALAPPDATA")
        .map(|local| PathBuf::from(local).join("Orthic Labs").join(APP))
        .filter(|local| local.is_dir())
        .unwrap_or(folder);
    let nested = folder.join("data");
    Ok(if nested.is_dir() { nested } else { folder })
}

/// The text of a file in the app's data root, or `None` when it does not exist.
pub fn data_file(name: &str) -> Step<Option<String>> {
    let path = data_root()?.join(name);
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("read {}: {error}", path.display())),
    }
}

pub struct App {
    running: RunningApp,
}

impl Deref for App {
    type Target = RunningApp;

    fn deref(&self) -> &RunningApp {
        &self.running
    }
}

impl DerefMut for App {
    fn deref_mut(&mut self) -> &mut RunningApp {
        &mut self.running
    }
}

impl App {
    /// The installed app, hidden and muted, ready once `#root` has content.
    pub fn launch(sc: &Scenario) -> Step<App> {
        App::launch_with(sc, false)
    }

    /// The app as a new install sees it: the owner's data is held aside until the snapshot restores it.
    pub fn launch_first_run(sc: &Scenario) -> Step<App> {
        App::launch_with(sc, true)
    }

    fn launch_with(sc: &Scenario, fresh: bool) -> Step<App> {
        let config = qa_config()?;
        let spec = OwnerLaunch::from_config(&config, sc.scratch("run"))
            .map_err(|error| format!("resolve the installed app: {error}"))?
            .hidden(true)
            .mute(true)
            .fresh_start(fresh)
            .ready(Locator::css("#root *"));
        let running = RunningApp::launch(spec, sc.tracker())
            .map_err(|error| format!("launch the app: {error}"))?;
        Ok(App { running })
    }

    /// Types an address into the focused field a path segment at a time. Sent in one burst on the Mac, the keys after
    /// about thirty characters land outside the field, where "/" opens Stream's search.
    pub fn type_address(&self, address: &str) -> Step<()> {
        for piece in address.split_inclusive('/') {
            must("type the address", self.running.type_text(piece, None))?;
        }
        Ok(())
    }

    pub fn page_text(&self) -> String {
        match self.running.dom(&Locator::css("body"), false, None) {
            Ok(reply) => reply
                .matches
                .into_iter()
                .next()
                .map_or_else(String::new, |found| found.text),
            Err(error) => format!("<page unreadable: {error}>"),
        }
    }

    pub fn text_of(&self, css: &str) -> Step<String> {
        let locator = Locator::css(css);
        self.running
            .dom(&locator, false, None)
            .map_err(|error| format!("read {}: {error}", locator.describe()))?
            .matches
            .into_iter()
            .next()
            .map(|found| found.text)
            .ok_or_else(|| format!("{} is not on the page", locator.describe()))
    }

    pub fn count(&self, css: &str) -> Step<u64> {
        let locator = Locator::css(css);
        self.running
            .dom(&locator, false, None)
            .map(|reply| reply.count)
            .map_err(|error| format!("read {}: {error}", locator.describe()))
    }

    pub fn press(&self, css: &str) -> Step<()> {
        let locator = Locator::css(css);
        self.running
            .click(&locator, &ClickOpts::default(), None)
            .map_err(|error| format!("click {}: {error}", locator.describe()))
    }

    pub fn wait_present(&self, css: &str) -> Step<()> {
        self.wait_ui(WaitSpec::new(
            WaitTarget::One(Locator::css(css)),
            WaitState::Present,
        ))
    }

    /// Wait until the element is at least this many pixels high: present is not the same as seen.
    pub fn wait_height(&self, css: &str, least: f64) -> Step<()> {
        let locator = Locator::css(css);
        wait_until(&format!("{css} to be {least} pixels high"), UI, || {
            let reply = self
                .running
                .dom(&locator, false, None)
                .map_err(|error| format!("read {}: {error}", locator.describe()))?;
            let height = reply.matches.first().and_then(|found| found.rect());
            Ok(height.filter(|(_, _, _, h)| *h >= least).map(|_| ()))
        })
    }

    pub fn wait_state(&self, css: &str, state: WaitState) -> Step<()> {
        self.wait_ui(WaitSpec::new(WaitTarget::One(Locator::css(css)), state))
    }

    pub fn wait_ui(&self, spec: WaitSpec) -> Step<()> {
        let spec = spec.timeout(UI);
        self.running
            .wait_for(&spec, None)
            .map(|_| ())
            .map_err(|error| {
                format!(
                    "{error}; page text: {}",
                    rightkit_qa::util::tail(&self.page_text(), 600)
                )
            })
    }

    pub fn wait_root_text(&self) -> Step<()> {
        self.wait_ui(WaitSpec::text_non_empty(Locator::css(ROOT)))
    }

    /// Fails when the app asks the user to accept anything.
    pub fn refuse_accept_step(&self) -> Step<()> {
        let found = self.count(ACCEPT_STEP)?;
        if found > 0 {
            return Err(format!(
                "an accept step is on the screen ({found} matches); page text: {}",
                rightkit_qa::util::tail(&self.page_text(), 600)
            ));
        }
        Ok(())
    }

    /// The first-run screen: a link for the licence and for each notice, and nothing to accept.
    pub fn check_notice_step(&self) -> Step<()> {
        self.wait_ui(WaitSpec::any_of(
            vec![Locator::css(NOTICE_STEP), Locator::css(ACCEPT_STEP)],
            WaitState::Present,
        ))?;
        self.refuse_accept_step()?;
        let locator = Locator::css(NOTICE_LINKS);
        let links: Vec<String> = self
            .running
            .dom(&locator, true, None)
            .map_err(|error| format!("read {}: {error}", locator.describe()))?
            .matches
            .into_iter()
            .map(|found| found.text)
            .collect();
        for title in NOTICE_TITLES {
            if !links.iter().any(|link| link.trim() == title) {
                return Err(format!(
                    "the first run has no `{title}` link; links: {links:?}"
                ));
            }
        }
        Ok(())
    }

    /// The first-run path: the notice step (if setup is shown), then the main view. Nothing is accepted on the way.
    pub fn enter_main_view(&self) -> Step<()> {
        self.wait_ui(WaitSpec::any_of(
            vec![
                Locator::css(SETUP),
                Locator::css(ACCEPT_STEP),
                Locator::css(HOME),
            ],
            WaitState::Present,
        ))?;
        self.refuse_accept_step()?;
        if self.count(SETUP)? > 0 {
            self.check_notice_step()?;
            self.press(SETUP_FINISH)?;
        }
        self.wait_present(HOME)?;
        self.refuse_accept_step()
    }

    pub fn assert_healthy(&self) -> Step<()> {
        let health = self
            .running
            .health(None)
            .map_err(|error| format!("owner door health: {error}"))?;
        if !health.owner_session {
            return Err("the owner door did not report an owner session".to_owned());
        }
        if health.app != APP {
            return Err(format!(
                "the owner door answers for `{}`, not `{APP}`",
                health.app
            ));
        }
        Ok(())
    }

    pub fn stop_checked(&mut self) -> Step<QuitReport> {
        let report = self
            .running
            .quit()
            .map_err(|error| format!("stop the app: {error}"))?;
        if !(report.process_gone && report.endpoint_closed) {
            return Err(format!(
                "app pid {} not fully stopped (process_gone={}, endpoint_closed={})",
                report.pid, report.process_gone, report.endpoint_closed
            ));
        }
        Ok(report)
    }
}
