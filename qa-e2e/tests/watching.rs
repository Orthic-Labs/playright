//! J-010: what the screens promise. Discover filters by genre and Back keeps its place; an episode marked watched stays
//! marked; a source that answers 404 is replaced without a word from the person; leaving the player stops it.
//! The film plays with the volume at 0: a clip with no audio track plays first (see J-007).
use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;
use std::time::{Duration, Instant};

const ADDON: &str =
    "https://raw.githubusercontent.com/Orthic-Labs/stream/c2cc48655796a3a8df4bcbbc5c9c719be8ba072a/qa-e2e/addon/manifest.json";
const DISCOVER: &str = "[data-testid=\"discover\"]";
const CARD: &str = "[data-testid=\"discover\"] .pr-grid > .pr-poster[data-meta-id]:first-child";
const GENRE: &str = "[aria-label=\"Genre\"] button:nth-child(3)";
const DETAIL: &str = "[data-testid=\"detail\"]";
const PLAYER: &str = "[data-testid=\"player\"]";
const VOLUME: &str = "[data-testid=\"player\"] input[aria-label=\"Volume\"]";
const FIRST_TICK: &str = "[data-testid=\"detail\"] .pr-episode-list li:first-child .pr-tick";
const BACK: &str = "[data-testid=\"detail\"] .pr-back";

fn discover(app: &App) -> Step<()> {
    app.press("[data-testid=\"nav-discover\"]")?;
    app.wait_present(CARD)?;
    app.press(GENRE)?;
    wait_until("the summary to name the genre", UI, || {
        Ok(app.text_of(".pr-summary")?.contains(" in ").then_some(()))
    })?;
    let summary = app.text_of(".pr-summary")?;
    app.press(CARD)?;
    app.wait_present(DETAIL)?;
    app.press(BACK)?;
    app.wait_present(DISCOVER)?;
    let after = app.text_of(".pr-summary")?;
    if summary != after {
        return Err(format!(
            "Back changed the list from {summary:?} to {after:?}"
        ));
    }
    println!("[watching] discover: {summary}");
    Ok(())
}

fn ticked(app: &App) -> Step<bool> {
    let tick = must(
        "read the mark",
        app.dom_one(&Locator::css(FIRST_TICK), None),
    )?;
    Ok(tick.attr("aria-pressed") == Some("true"))
}

fn marks(app: &App) -> Step<()> {
    app.press("[data-testid=\"nav-discover\"]")?;
    app.press("[aria-label=\"Type\"] button:nth-child(3)")?;
    wait_until("a list of series", UI, || {
        Ok(app
            .text_of(".pr-summary")?
            .contains(" series,")
            .then_some(()))
    })?;
    app.press(CARD)?;
    app.wait_present(FIRST_TICK)?;
    let before = ticked(app)?;
    app.press(FIRST_TICK)?;
    wait_until("the mark to change", UI, || {
        Ok((ticked(app)? != before).then_some(()))
    })?;
    app.press(BACK)?;
    app.wait_present(CARD)?;
    app.press(CARD)?;
    app.wait_present(FIRST_TICK)?;
    wait_until("the mark to be remembered", UI, || {
        Ok((ticked(app)? != before).then_some(()))
    })?;
    println!("[watching] an episode's mark is remembered");
    Ok(())
}

/// Home's rows arrive one by one and push each other down, and a press goes to where its target was: one sent
/// while they arrive lands on a neighbour.
fn settled(app: &App, css: &str) -> Step<()> {
    let mut last = (String::new(), Instant::now());
    wait_until("the screen to stop moving", UI, || {
        let text = app.text_of(css)?;
        if text != last.0 {
            last = (text, Instant::now());
        }
        Ok((last.1.elapsed() >= Duration::from_millis(1500)).then_some(()))
    })
}

/// Says which wait ran out: several here wait for the same thing.
fn step(what: &str, outcome: Step<()>) -> Step<()> {
    outcome.map_err(|error| format!("{what}: {error}"))
}

fn source(app: &App, name: &str) -> Step<()> {
    app.press("[data-testid=\"provider-stremio\"]")?;
    let film = "[data-testid=\"home\"] [data-meta-id=\"prtest-bbb\"]";
    app.wait_present(film)?;
    settled(app, "[data-testid=\"home\"]")?;
    app.press(film)?;
    step(
        &format!("{name}: the film's page"),
        app.wait_present(DETAIL),
    )?;
    wait_until("the film's own page", UI, || {
        Ok(app
            .text_of(DETAIL)?
            .contains("Big Buck Bunny")
            .then_some(()))
    })?;
    app.wait_present("[data-testid=\"how-picked\"]")?;
    app.press("[data-testid=\"how-picked\"]")?;
    app.press("[data-testid=\"all-sources\"]")?;
    let at = if name == "Dead" { 4 } else { 1 };
    app.press(&format!(
        "[data-testid=\"detail\"] .pr-stream-list li:nth-child({at}) [data-testid=\"stream\"]"
    ))?;
    step(&format!("{name}: the player"), app.wait_present(PLAYER))
}

fn position(app: &App) -> Step<Option<u64>> {
    let text = app.text_of(".pr-time").unwrap_or_default();
    let clock = text.split('/').next().unwrap_or_default();
    Ok(clock.trim().split(':').try_fold(0u64, |total, part| {
        part.parse::<u64>().ok().map(|n| total * 60 + n)
    }))
}

fn plays(app: &App, what: &str) -> Step<()> {
    wait_until(what, UI, || {
        must("show the controls", app.key("F9", None))?;
        Ok(position(app)?.filter(|at| *at >= 2).map(|_| ()))
    })
}

fn dead_source(app: &App) -> Step<()> {
    source(app, "Silent")?;
    plays(app, "the silent clip to play")?;
    app.press(VOLUME)?;
    must("volume to 0", app.key("Home", None))?;
    app.press("[data-testid=\"player-back\"]")?;
    step("back from the silent clip", app.wait_present(DETAIL))?;
    source(app, "Dead")?;
    plays(app, "another source to take over from the dead one")?;
    let volume = must("read the volume", app.dom_one(&Locator::css(VOLUME), None))?;
    println!(
        "[watching] a dead source was replaced; volume {:?}",
        volume.attr("aria-valuenow")
    );
    app.press("[data-testid=\"player-back\"]")?;
    step("back from the replacement", app.wait_present(DETAIL))?;
    if app.count(PLAYER)? > 0 {
        return Err("the player stayed after Back".to_owned());
    }
    Ok(())
}

fn watching_scenario(sc: &Scenario) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("reach the main view", app.enter_main_view())?;
    let mut failed = Vec::new();
    for (name, part) in [
        ("discover", discover as fn(&App) -> Step<()>),
        ("marks", marks),
    ] {
        if let Err(error) = part(&app) {
            failed.push(format!("{name}: {error}; page text: {}", app.page_text()));
        }
    }
    app.press("[data-testid=\"nav-addons\"]")?;
    app.wait_present("[data-testid=\"addon-url\"]")?;
    app.press("[data-testid=\"addon-url\"]")?;
    app.type_address(ADDON)?;
    app.press("[data-testid=\"addon-install\"]")?;
    wait_until("the add-on to be listed", UI, || {
        Ok(app
            .text_of(".pr-addon-list")?
            .contains("PlayRight QA")
            .then_some(()))
    })?;
    if let Err(error) = dead_source(&app) {
        failed.push(format!(
            "dead source: {error}; page text: {}",
            app.page_text()
        ));
    }
    must("stop the app", app.stop_checked())?;
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("; "))
    }
}

#[test]
fn the_screens_do_what_they_say() {
    harness()
        .expect("the QA harness")
        .scenario("journey J-010", "fast", &[PLATFORM], |sc: &Scenario| {
            check(watching_scenario(sc))
        })
        .require_ran();
}
