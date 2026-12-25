//! J-004: every service in the registry, and the DRM check, opens from the source tray, signed out.
//! A page that cannot open leaves its error in the shell. A page that opens becomes a second view in the main window, and
//! from then on the owner door has no `main` webview window to answer for (Tauri's `get_webview_window` returns none for
//! a window with two views), so each service gets its own launch. The door never reaches a service page: what the page
//! shows and whether it plays is the owner's playback matrix (docs/compatibility).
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
const SECOND_VIEW: &str = "window_not_found";

fn open(sc: &Scenario, id: &str) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("reach the main view", app.enter_main_view())?;
    let tile = format!("[data-testid=\"tile-{id}\"]");
    app.press(SOURCE_SWITCHER)?;
    app.wait_present(&tile)?;
    app.press(&tile)?;
    let opened = wait_until("the page to open or fail", UI, || {
        match app.count(SERVICE_FAILURE) {
            Ok(0) => Ok(None),
            Ok(_) => Ok(Some(Err(app.text_of(SERVICE_AREA)?))),
            Err(error) if error.contains(SECOND_VIEW) => Ok(Some(Ok(()))),
            Err(error) => Err(error),
        }
    });
    must("stop the app", app.stop_checked())?;
    opened?
}

fn services_scenario(sc: &Scenario) -> Step<()> {
    let failed: Vec<String> = SERVICES
        .iter()
        .filter_map(|id| open(sc, id).err().map(|error| format!("{id}: {error}")))
        .collect();
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("; "))
    }
}

#[test]
fn every_service_opens_from_the_tray_signed_out() {
    harness()
        .expect("the QA harness")
        .scenario("journey J-004", "fast", &[PLATFORM], |sc: &Scenario| {
            check(services_scenario(sc))
        })
        .require_ran();
}
