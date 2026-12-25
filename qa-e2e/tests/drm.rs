//! J-006: the DRM check opens and its page reports the key systems the web view has. The page's own words are printed and
//! kept as evidence. A reported key system is not proof that a service plays.
use std::path::Path;

use playright_qa_e2e::shell::Shell;
use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;

const SYSTEMS: [&str; 5] = ["widevine", "playready", "fairplay", "clearkey", "clear key"];

fn drm_scenario(sc: &Scenario, evidence: &Path) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("reach the main view", app.enter_main_view())?;
    app.press(SOURCE_SWITCHER)?;
    app.wait_present("[data-testid=\"tile-drm-check\"]")?;
    app.press("[data-testid=\"tile-drm-check\"]")?;
    let shell = Shell::of(&app)?;
    let reported = wait_until("the page to report key systems", UI, || {
        let texts = shell.texts()?;
        let names = |text: &String| {
            let text = text.to_lowercase();
            SYSTEMS.iter().any(|system| text.contains(system))
        };
        Ok(texts.iter().any(names).then_some(()))
    });
    let page = shell.texts()?.join("\n");
    println!("[drm] page:\n{page}");
    must("keep the page's text", std::fs::write(evidence, &page))?;
    must("stop the app", app.stop_checked())?;
    reported
}

#[test]
fn the_drm_check_reports_the_key_systems() {
    let harness = harness().expect("the QA harness");
    let evidence = harness.evidence_root().join("J-006-drm-page.txt");
    harness
        .scenario("journey J-006", "fast", &[PLATFORM], |sc: &Scenario| {
            check(drm_scenario(sc, &evidence))
        })
        .require_ran();
}
