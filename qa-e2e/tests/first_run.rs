//! J-003: the first run records the legal acceptance in the native receipt, keeps the setup progress in the settings
//! document, and is not shown again on relaunch. When the agreed text has changed since, the agreement is asked for once
//! more and agreeing opens Home, with no other setup screen in between. The owner door has no script, so the receipt and the settings are
//! read from the app's data root (covered by the snapshot), not through the app's commands.
use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;

const RECEIPT: &str = "legal-receipt.json";
const SETTINGS: &str = "settings.json";

fn first_run_scenario(sc: &Scenario) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("the owner door reports health", app.assert_healthy())?;
    must("#root has rendered text", app.wait_root_text())?;

    let gate_shown = must("read the legal gate", app.count(LEGAL_GATE))? > 0;
    if gate_shown {
        let before = must("read the receipt before agreeing", data_file(RECEIPT))?;
        if before
            .as_deref()
            .is_some_and(|text| text.contains("individual"))
        {
            return Err(
                "a receipt with an eligibility basis exists before the user agreed".to_owned(),
            );
        }
    }
    must("reach the main view", app.enter_main_view())?;

    let receipt = must("read the receipt", data_file(RECEIPT))?
        .ok_or_else(|| format!("no {RECEIPT} in the app's data root after the agreement"))?;
    if !receipt.contains("individual") {
        return Err(format!(
            "{RECEIPT} does not record the individual eligibility basis"
        ));
    }
    let settings = must("read the settings", data_file(SETTINGS))?
        .ok_or_else(|| format!("no {SETTINGS} in the app's data root after setup"))?;
    if !(settings.contains("onboarding.state") && settings.contains("legal")) {
        return Err(format!(
            "{SETTINGS} does not hold the onboarding progress with the legal step"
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
    if must(
        "read the legal gate after the restart",
        app.count(LEGAL_GATE),
    )? > 0
    {
        return Err("the accepted agreement is shown again on relaunch".to_owned());
    }
    must("stop the app again", app.stop_checked())?;

    must("make the agreed text an older one", age_the_agreement())?;
    let mut app = must("launch the app after the text changed", App::launch(sc))?;
    must(
        "the agreement is asked for again",
        app.wait_present(LEGAL_AGREE),
    )?;
    must("agreeing again opens the main view", app.enter_main_view())?;
    must("stop the app a third time", app.stop_checked())?;
    Ok(())
}

/// Replace the text hash in both stored acceptances, as if the user had agreed to an earlier text. The app is stopped,
/// and the snapshot puts the real records back after the run.
fn age_the_agreement() -> Step<()> {
    let receipt = data_file(RECEIPT)?.ok_or_else(|| format!("no {RECEIPT}"))?;
    let hash = serde_json::from_str::<serde_json::Value>(&receipt)
        .map_err(|error| format!("parse {RECEIPT}: {error}"))?
        .pointer("/values/documentsHash")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("{RECEIPT} records no text hash"))?;
    let older = "0".repeat(hash.len());
    for name in [RECEIPT, SETTINGS] {
        let text = data_file(name)?.ok_or_else(|| format!("no {name}"))?;
        if !text.contains(&hash) {
            return Err(format!("{name} does not hold the accepted text hash"));
        }
        std::fs::write(data_root()?.join(name), text.replace(&hash, &older))
            .map_err(|error| format!("write {name}: {error}"))?;
    }
    Ok(())
}

#[test]
fn the_first_run_agreement_is_recorded_and_not_shown_again() {
    harness()
        .expect("the QA harness")
        .scenario("journey J-003", "fast", &[PLATFORM], |sc: &Scenario| {
            check(first_run_scenario(sc))
        })
        .require_ran();
}
