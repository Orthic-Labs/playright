//! J-004: every service in the registry, and the DRM check, opens from the source tray without an error, signed out.
//! The owner door reaches the app's own window only, never a service page, so this proves the shell opened the page; what
//! the page shows and whether it plays is the owner's playback matrix (docs/compatibility).
use std::path::Path;
use std::time::{Duration, Instant};

use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;

const SERVICES: [&str; 7] = [
    "drm-check",
    "youtube",
    "soundcloud",
    "netflix",
    "prime",
    "hotstar",
    "appletv",
];
/// How long a page gets to fail after it opens.
const SETTLE: Duration = Duration::from_secs(5);

fn open(app: &App, id: &str) -> Step<()> {
    let tile = format!("[data-testid=\"tile-{id}\"]");
    app.press(SOURCE_SWITCHER)?;
    app.wait_present(&tile)?;
    app.press(&tile)?;
    app.wait_present(SERVICE_AREA)?;
    let settled = Instant::now() + SETTLE;
    wait_until("the page to stay open without an error", UI, || {
        if app.count(SERVICE_FAILURE)? > 0 {
            return Ok(Some(false));
        }
        Ok((Instant::now() > settled).then_some(true))
    })?
    .then_some(())
    .ok_or(app.text_of(SERVICE_AREA)?)?;
    app.press(SOURCE_SWITCHER)?;
    app.wait_present(TRAY)?;
    let state = app.text_of(&tile)?;
    app.press(SOURCE_SWITCHER)?;
    if state.contains("Showing now") {
        Ok(())
    } else {
        Err(format!("the tray says: {state}"))
    }
}

fn services_scenario(sc: &Scenario, evidence: &Path) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("reach the main view", app.enter_main_view())?;
    let mut failed = Vec::new();
    for id in SERVICES {
        if let Err(error) = open(&app, id) {
            must(
                "capture the failure",
                app.screenshot_to(&evidence.join(format!("J-004-{id}.png")), None, None),
            )?;
            failed.push(format!("{id}: {error}"));
        }
    }
    must("stop the app", app.stop_checked())?;
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("; "))
    }
}

#[test]
fn every_service_opens_from_the_tray_signed_out() {
    let harness = harness().expect("the QA harness");
    let evidence = harness.evidence_root().to_path_buf();
    harness
        .scenario("journey J-004", "fast", &[PLATFORM], |sc: &Scenario| {
            check(services_scenario(sc, &evidence))
        })
        .require_ran();
}
