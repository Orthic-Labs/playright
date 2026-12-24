//! PlayRight's native QA helpers. Every journey drives the installed app through the owner door of its
//! rightkit-control service (ADR-0005): eyes (DOM, accessibility, screenshot) and hands (pointer, keys) only, no
//! script and no private command. State the window cannot show is read from the app's data folder, which
//! rightkit-qa's snapshot covers and restores.
use std::path::PathBuf;
use std::time::Duration;

use rightkit_qa::config::QaConfig;
use rightkit_qa::harness::{Harness, Scenario};
use rightkit_qa::owner_launch::OwnerLaunch;

pub use rightkit_qa::app_driver::{check, must, wait_until, AppDriver as App, LegalGate, Step};
pub use rightkit_qa::owner::{Locator, WaitSpec};

pub const UI: Duration = Duration::from_secs(30);

#[cfg(target_os = "macos")]
pub const PLATFORM: &str = "platform:darwin";
#[cfg(not(target_os = "macos"))]
pub const PLATFORM: &str = "platform:windows";

/// The app id the owner door reports (`rightkit_control::builder("playright")`).
const APP: &str = "playright";
const LOCK_FILE: &str = "playright-native-e2e.lock";
pub const ROOT: &str = "#root";

pub const LEGAL_GATE: &str = "[data-testid=\"onboarding-legal\"]";
pub const LEGAL_AGREE: &str = "[data-testid=\"onboarding-legal\"] .rk-legal-gate__agree";
pub const LEGAL_INDIVIDUAL: &str =
    "input[name=\"rk-legal-gate-eligibility\"][value=\"individual\"]";
pub const LEGAL_CHECKBOX: &str = ".rk-legal-gate__checkbox-row input";
pub const SETUP_FINISH: &str = "[data-testid=\"onboarding\"] footer button:last-child";
pub const PLATFORM_TEXT: &str = "[data-testid=\"platform\"]";
pub const RUN_DOCTOR: &str = "[data-testid=\"run-doctor\"]";
pub const DOCTOR_TEXT: &str = "[data-testid=\"doctor\"]";

pub const LEGAL: LegalGate<'static> = LegalGate {
    gate: LEGAL_GATE,
    agree: LEGAL_AGREE,
    eligibility: LEGAL_INDIVIDUAL,
    checkbox: LEGAL_CHECKBOX,
};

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

/// The app's private data root, `<app folder>/data` (`playright_protocol::app_data_root`), under the folder the
/// `[snapshot]` resolves.
pub fn data_root() -> Step<PathBuf> {
    let folder = qa_config()?
        .real_data_dir()
        .map_err(|error| format!("resolve the app's data folder: {error:?}"))?;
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

/// The installed app, hidden and muted, ready once `#root` has content.
pub fn launch(sc: &Scenario) -> Step<App> {
    let spec = OwnerLaunch::from_config(&qa_config()?, sc.scratch("run"))
        .map_err(|error| format!("resolve the installed app: {error}"))?
        .hidden(true)
        .mute(true)
        .fresh_start(false)
        .ready(Locator::css("#root *"));
    Ok(App::launch(spec, sc.tracker(), UI)?.page_text_in_errors())
}
