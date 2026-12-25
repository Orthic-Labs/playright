//! J-009: Torrentio is set up on PlayRight's own screen: options are chosen, saved, and shown again when it is reopened.
use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;

const ADDONS_TAB: &str = ".pr-bar-nav button:nth-child(3)";
const ADDRESS: &str = "[data-testid=\"addon-url\"]";
const SCREEN: &str = "[data-testid=\"torrentio\"]";
const ONE_SOURCE: &str = "[data-testid=\"source-yts\"]";
const FOUR_K: &str = "[data-testid=\"quality-4k\"]";
const LIMIT: &str = "[data-testid=\"torrentio-limit\"]";
const SAVE: &str = "[data-testid=\"torrentio-save\"]";
const CHOSEN: &str = "[data-testid^=\"source-\"][aria-pressed=\"true\"]";

fn torrentio_scenario(sc: &Scenario) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("reach the main view", app.enter_main_view())?;
    app.press(ADDONS_TAB)?;
    app.wait_present(ADDRESS)?;
    app.press(ADDRESS)?;
    must(
        "type the address",
        app.type_text("torrentio.strem.fun", None),
    )?;
    app.press("[data-testid=\"addon-configure\"]")?;
    app.wait_present(SCREEN)?;
    app.press("[data-testid=\"torrentio\"] section:nth-of-type(2) .pr-actions button:last-child")?;
    app.press(ONE_SOURCE)?;
    app.press(FOUR_K)?;
    app.press(LIMIT)?;
    must("type the limit", app.type_text("5", None))?;
    app.press(SAVE)?;
    wait_until("the settings to be saved", UI, || {
        Ok(app.text_of(SCREEN)?.contains("Saved.").then_some(()))
    })?;

    app.press(ADDONS_TAB)?;
    app.wait_present(".pr-addon-list")?;
    wait_until("one Torrentio in the list", UI, || {
        let list = app.text_of(".pr-addon-list")?;
        Ok((list.matches("Torrentio").count() == 1).then_some(()))
    })?;
    app.press(".pr-addon-list [data-testid=\"addon-settings\"]")?;
    app.wait_present(SCREEN)?;
    let chosen = app.count(CHOSEN)?;
    if chosen != 1 || app.count("[data-testid=\"source-yts\"][aria-pressed=\"true\"]")? != 1 {
        return Err(format!(
            "reopened with {chosen} sources chosen, not the one that was saved"
        ));
    }
    if app.count("[data-testid=\"quality-4k\"][aria-pressed=\"false\"]")? != 1 {
        return Err("4K was turned off, and is on after reopening".to_owned());
    }
    must("stop the app", app.stop_checked())?;
    Ok(())
}

#[test]
fn torrentio_is_set_up_on_playrights_own_screen() {
    harness()
        .expect("the QA harness")
        .scenario("journey J-009", "fast", &[PLATFORM], |sc: &Scenario| {
            check(torrentio_scenario(sc))
        })
        .require_ran();
}
