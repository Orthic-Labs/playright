//! J-002: the installed app launches hidden on the owner's real data under a snapshot and restore, passes the first-run
//! agreement when it is shown, and Home shows the Cinemeta catalogue rows its engine fetched.
use std::path::Path;
use std::time::Duration;

use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;

const ART: Duration = Duration::from_secs(8);

fn app_launch_scenario(sc: &Scenario, home_png: &Path) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("the owner door reports health", app.assert_healthy())?;
    must("#root has rendered text", app.wait_root_text())?;
    must("reach the main view", app.enter_main_view())?;

    let rows = must(
        "Home to show Cinemeta rows with titles",
        wait_until("a Cinemeta shelf with posters", UI, || {
            let titles = app.count(HOME_POSTER)?;
            Ok((titles > 0 && app.text_of(HOME)?.contains("Cinemeta")).then_some(titles))
        }),
    );
    // The poster art loads after the rows; the window cannot say when, so the picture waits for it.
    std::thread::sleep(ART);
    // Taken whether or not the rows came, so a failure shows what Home showed.
    must("capture Home", app.screenshot_to(home_png, None, None))?;
    if let Err(error) = rows {
        return Err(format!("{error}; page text: {}", app.page_text()));
    }

    must("stop the app", app.stop_checked())?;
    Ok(())
}

#[test]
fn the_app_launches_and_home_shows_the_cinemeta_rows() {
    let harness = harness().expect("the QA harness");
    let home_png = harness.evidence_root().join("J-002-home.png");
    harness
        .scenario("journey J-002", "fast", &[PLATFORM], |sc: &Scenario| {
            check(app_launch_scenario(sc, &home_png))
        })
        .require_ran();
}
