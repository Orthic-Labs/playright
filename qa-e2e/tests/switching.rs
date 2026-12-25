//! J-005: with a service open, the source tray opens above its page and switches to the next service, again and again,
//! and the window keeps answering.
//! The owner door has no main webview window once a service page shares it (see J-004), so the shell is read and pressed
//! through its accessibility tree: semantic presses only, which reach a hidden window and never move the pointer, the
//! keyboard or the focus.
use playright_qa_e2e::shell::{is_switcher, is_tile, named, Shell};
use playright_qa_e2e::*;
use rightkit_automation::Node;
use rightkit_qa::harness::Scenario;

const FIRST: &str = "youtube";
/// Each is pressed while the one before it is showing. The names are the registry's.
const THEN: [&str; 6] = [
    "SoundCloud",
    "YouTube",
    "Prime Video",
    "YouTube",
    "Prime Video",
    "SoundCloud",
];
/// The shell's own text behind a service page. It is centred in the content area, so it moves down with it.
fn behind_page(node: &Node) -> bool {
    named(node, &|name| name.starts_with("Opening"))
}

fn page_top(shell: &Shell) -> Step<Option<f64>> {
    shell.read(|_, root| root.find(&behind_page)?.frame.as_ref().map(|frame| frame.y))
}

fn switch_to(shell: &Shell, service: &str) -> Step<()> {
    let closed = wait_until("the content area", UI, || page_top(shell))?;
    shell.press("the source switcher", &is_switcher)?;
    wait_until("the page to make room for the tray", UI, || {
        Ok(page_top(shell)?.filter(|open| *open > closed))
    })?;
    shell.press(&format!("the {service} tile"), &|node| {
        is_tile(node, service)
    })?;
    wait_until("the switcher to name the service", UI, || {
        shell.read(|_, root| {
            root.find(&|node| is_switcher(node) && named(node, &|name| name.contains(service)))
                .map(|_| ())
        })
    })
}
fn switching_scenario(sc: &Scenario) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("reach the main view", app.enter_main_view())?;
    app.press(SOURCE_SWITCHER)?;
    let tile = format!("[data-testid=\"tile-{FIRST}\"]");
    app.wait_present(&tile)?;
    app.press(&tile)?;

    let shell = Shell::of(&app)?;
    let mut outcome = Ok(());
    for (step, service) in THEN.iter().enumerate() {
        outcome = switch_to(&shell, service)
            .map_err(|error| format!("switch {} to {service}: {error}", step + 1));
        if outcome.is_err() {
            break;
        }
    }
    must("stop the app", app.stop_checked())?;
    outcome
}

#[test]
fn the_tray_opens_over_a_service_and_switches_without_freezing() {
    harness()
        .expect("the QA harness")
        .scenario("journey J-005", "fast", &[PLATFORM], |sc: &Scenario| {
            check(switching_scenario(sc))
        })
        .require_ran();
}
