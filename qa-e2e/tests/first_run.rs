//! J-003: a first run links the licence and the notices, asks the user to accept nothing, opens the app, keeps the
//! setup progress in the settings document, and is not shown again on relaunch. The owner door has no script, so the
//! receipt and the settings are read from the app's data root (covered by the snapshot), not through the app's commands.
use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;

const RECEIPT: &str = "legal-receipt.json";
const SETTINGS: &str = "settings.json";

fn first_run_scenario(sc: &Scenario) -> Step<()> {
    let mut app = must("launch the app as a new install", App::launch_first_run(sc))?;
    must("the owner door reports health", app.assert_healthy())?;
    must("#root has rendered text", app.wait_root_text())?;

    must(
        "the first run links the licence and notices with nothing to accept",
        app.check_notice_step(),
    )?;
    must("reach the main view", app.enter_main_view())?;

    let receipt = must("read the receipt", data_file(RECEIPT))?;
    if receipt
        .as_deref()
        .is_some_and(|text| text.contains("individual") || text.contains("enterprise"))
    {
        return Err(format!(
            "{RECEIPT} records an acceptance nobody was asked for"
        ));
    }
    let settings = must("read the settings", data_file(SETTINGS))?
        .ok_or_else(|| format!("no {SETTINGS} in the app's data root after setup"))?;
    if !(settings.contains("onboarding.state") && settings.contains("\"notice\"")) {
        return Err(format!(
            "{SETTINGS} does not hold the onboarding progress with the notice step"
        ));
    }
    must("stop the app", app.stop_checked())?;

    let mut app = must("launch the app again", App::launch(sc))?;
    must(
        "the owner door reports health after the restart",
        app.assert_healthy(),
    )?;
    must(
        "the main view is shown after the restart",
        app.wait_present(HOME),
    )?;
    must("no accept step after the restart", app.refuse_accept_step())?;
    if must("read setup after the restart", app.count(SETUP))? > 0 {
        return Err("the first-run notices are shown again on relaunch".to_owned());
    }
    must("stop the app again", app.stop_checked())?;
    Ok(())
}

#[test]
fn the_first_run_shows_notices_without_an_accept_step() {
    let _one = one_at_a_time();
    harness()
        .expect("the QA harness")
        .scenario("journey J-003", "fast", &[PLATFORM], |sc: &Scenario| {
            check(first_run_scenario(sc))
        })
        .require_ran();
}
