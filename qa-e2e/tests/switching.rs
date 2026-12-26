//! J-005: with a service open, the title bar buttons switch to the next service, again and again,
//! and the window keeps answering. Mini mode then opens and closes over the page.
//! The owner door has no main webview window once a service page shares it (see J-004), so the shell is read and pressed
//! through its accessibility tree: semantic presses only, which reach a hidden window and never move the pointer, the
//! keyboard or the focus.
use playright_qa_e2e::shell::{is_provider, named, shows, Shell};
use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;

const FIRST: &str = "youtube";
/// Each is pressed while the one before it is showing. The names are the registry's.
const THEN: [&str; 7] = [
    "YouTube Music",
    "SoundCloud",
    "YouTube",
    "Prime Video",
    "YouTube",
    "Prime Video",
    "SoundCloud",
];

fn switch_to(shell: &Shell, service: &str) -> Step<()> {
    shell.press(&format!("the {service} button"), &|node| {
        is_provider(node, service)
    })?;
    wait_until("the shell to show the service", UI, || {
        shell.read(|_, root| root.find(&|node| shows(node, service)).map(|_| ()))
    })
}

fn switching_scenario(sc: &Scenario) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("reach the main view", app.enter_main_view())?;
    let first = format!("[data-testid=\"provider-{FIRST}\"]");
    app.wait_present(&first)?;
    app.press(&first)?;

    let shell = Shell::of(&app)?;
    let mut outcome = Ok(());
    for (step, service) in THEN.iter().enumerate() {
        outcome = switch_to(&shell, service)
            .map_err(|error| format!("switch {} to {service}: {error}", step + 1));
        if outcome.is_err() {
            break;
        }
    }
    let outcome = outcome.and_then(|()| {
        for (press, then) in [
            ("Mini mode", "Leave mini mode"),
            ("Leave mini mode", "Mini mode"),
        ] {
            shell.press(press, &|node| named(node, &|name| name == press))?;
            wait_until(then, UI, || {
                shell.read(|_, root| {
                    root.find(&|node| named(node, &|name| name == then))
                        .map(|_| ())
                })
            })?;
        }
        Ok(())
    });
    must("stop the app", app.stop_checked())?;
    outcome
}

#[test]
fn the_buttons_switch_services_without_freezing() {
    harness()
        .expect("the QA harness")
        .scenario("journey J-005", "fast", &[PLATFORM], |sc: &Scenario| {
            check(switching_scenario(sc))
        })
        .require_ran();
}
