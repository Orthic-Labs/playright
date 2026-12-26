//! J-008: a platform turned off in Settings leaves the title bar at once, stays off after a restart, and comes back.
//! Every
//! section of the shared settings panel can be seen, and Settings says what the release server answers when asked.
use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;

const BUTTON: &str = "[data-testid=\"provider-netflix\"]";
const CHECKBOX: &str = "[data-testid=\"show-netflix\"]";
const NAV_LOG_CHECKBOX: &str = "[data-testid=\"nav-policy-log\"]";
const STORED: &str = "[data-testid=\"app-settings\"] [role=\"status\"]";
const SETTINGS: &str = "[aria-label=\"Settings\"]";
const UPDATE_CHECK: &str = "[data-setting-id=\"updates.status\"] button";
const UPDATE_ANSWER: &str =
    ":is([data-update-status=\"up_to_date\"], [data-update-status=\"available\"])";

fn gone(app: &App) -> Step<()> {
    wait_until("the Netflix button to go", UI, || {
        if app.count(BUTTON)? == 0 {
            return Ok(Some(()));
        }
        let page: String = app.page_text().chars().take(400).collect();
        Err(format!("the button is there and the page says: {page}"))
    })
}

fn platforms_scenario(sc: &Scenario) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("reach the main view", app.enter_main_view())?;
    app.wait_present(BUTTON)?;
    app.press(SETTINGS)?;
    app.wait_present(NAV_LOG_CHECKBOX)?;
    if app.count("[data-testid=\"nav-policy-log\"]:checked")? != 0 {
        return Err("per-run log policy started enabled by default".into());
    }
    app.wait_present(CHECKBOX)?;
    app.press(CHECKBOX)?;
    must("in Settings", gone(&app))?;
    // The button goes at once; the message says the choice is stored, so a restart may follow.
    must("the choice is stored", app.wait_present(STORED))?;
    // Per-run log mode turns on for this run only (#19) and resets to strict enforce on restart.
    app.wait_present(NAV_LOG_CHECKBOX)?;
    app.press(NAV_LOG_CHECKBOX)?;
    must("per-run log policy noted", app.wait_present(STORED))?;
    must("stop the app", app.stop_checked())?;

    let mut app = must("launch the app again", App::launch(sc))?;
    must("reach the main view again", app.enter_main_view())?;
    must("after the restart", gone(&app))?;
    app.press(SETTINGS)?;
    app.wait_present(NAV_LOG_CHECKBOX)?;
    if app.count("[data-testid=\"nav-policy-log\"]:checked")? != 0 {
        return Err("per-run log policy stayed enabled across restart".into());
    }
    app.wait_present(CHECKBOX)?;
    app.press(CHECKBOX)?;
    app.wait_present(BUTTON)?;
    for section in ["legal", "about", "updates"] {
        let tab = format!(".rk-settings__nav [data-section-id=\"{section}\"]");
        app.press(&tab)?;
        must(
            &format!("the {section} section has a height"),
            app.wait_height(".rk-settings__body", 80.0),
        )?;
    }
    app.press(UPDATE_CHECK)?;
    must(
        "the update check gets an answer",
        app.wait_present(UPDATE_ANSWER),
    )?;
    must("stop the app again", app.stop_checked())?;
    Ok(())
}

#[test]
fn a_platform_turned_off_leaves_the_title_bar() {
    harness()
        .expect("the QA harness")
        .scenario("journey J-008", "fast", &[PLATFORM], |sc: &Scenario| {
            check(platforms_scenario(sc))
        })
        .require_ran();
}
