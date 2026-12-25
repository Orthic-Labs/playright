//! J-008: a platform turned off in Settings leaves the title bar at once, stays off after a restart, and comes back.
use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;

const BUTTON: &str = "[data-testid=\"provider-netflix\"]";
const CHECKBOX: &str = "[data-testid=\"show-netflix\"]";
const SETTINGS: &str = "[aria-label=\"Settings\"]";

fn gone(app: &App) -> Step<()> {
    wait_until("the Netflix button to go", UI, || {
        Ok((app.count(BUTTON)? == 0).then_some(()))
    })
}

fn platforms_scenario(sc: &Scenario) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("reach the main view", app.enter_main_view())?;
    app.wait_present(BUTTON)?;
    app.press(SETTINGS)?;
    app.wait_present(CHECKBOX)?;
    app.press(CHECKBOX)?;
    gone(&app)?;
    must("stop the app", app.stop_checked())?;

    let mut app = must("launch the app again", App::launch(sc))?;
    must("reach the main view again", app.enter_main_view())?;
    gone(&app)?;
    app.press(SETTINGS)?;
    app.wait_present(CHECKBOX)?;
    app.press(CHECKBOX)?;
    app.wait_present(BUTTON)?;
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
