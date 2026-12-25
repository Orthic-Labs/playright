//! J-005: with a service open, the source tray opens above its page and switches to the next service, again and again,
//! and the window keeps answering.
//! The owner door has no main webview window once a service page shares it (see J-004), so the shell is read and pressed
//! through its accessibility tree: semantic presses only, which reach a hidden window and never move the pointer, the
//! keyboard or the focus.
use playright_qa_e2e::*;
use rightkit_automation::{
    native, ActOptions, Action, Automation, Guard, Limits, NativePlatform, Node, Policy, Target,
    Tier,
};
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
/// Deep enough for the shell and a service page beside it.
const LIMITS: Limits = Limits {
    max_depth: 40,
    max_nodes: 8000,
};

struct Shell {
    automation: Automation<NativePlatform>,
    target: Target,
}

fn named(node: &Node, says: &dyn Fn(&str) -> bool) -> bool {
    node.name.as_deref().is_some_and(says)
}

fn is_switcher(node: &Node) -> bool {
    named(node, &|name| name.starts_with("Source: "))
}

fn is_tile(node: &Node, service: &str) -> bool {
    node.role == "row"
        && named(node, &|name| {
            name.contains("Ctrl+") && name.contains(service)
        })
}

/// The shell's own text behind a service page. It is centred in the content area, so it moves down with it.
fn behind_page(node: &Node) -> bool {
    named(node, &|name| name.starts_with("Opening"))
}

impl Shell {
    fn of(app: &App) -> Step<Shell> {
        let pid = i32::try_from(app.pid()).map_err(|error| error.to_string())?;
        let automation = native(Policy::new(Vec::<String>::new()));
        let found = automation
            .apps()
            .into_iter()
            .find(|found| found.pid == pid)
            .ok_or("the app is not visible to the accessibility tree")?;
        automation.policy().allow(&found.app_id);
        must("begin", automation.begin_session(pid, "J-005"))?;
        Ok(Shell {
            automation,
            target: Target::app(pid),
        })
    }

    fn read<T>(&self, pick: impl FnOnce(&str, &Node) -> Option<T>) -> Step<Option<T>> {
        let snapshot = self
            .automation
            .snapshot(self.target.clone(), LIMITS)
            .map_err(|error| format!("read the window: {error}"))?;
        Ok(pick(&snapshot.id, &snapshot.root))
    }

    fn press(&self, what: &str, is: &dyn Fn(&Node) -> bool) -> Step<()> {
        let (snapshot, element) = wait_until(what, UI, || {
            self.read(|id, root| root.find(is).map(|node| (id.to_owned(), node.id.clone())))
        })?;
        let options = ActOptions {
            max_tier: Tier::Semantic,
            guard: Guard::Element,
            ..ActOptions::default()
        };
        let outcome = self
            .automation
            .act(&snapshot, Some(&element), Action::Press, &options)
            .map_err(|error| format!("press {what}: {error}"))?;
        if outcome.done() {
            Ok(())
        } else {
            Err(format!("press {what}: {:?}", outcome.receipt.result))
        }
    }

    fn page_top(&self) -> Step<Option<f64>> {
        self.read(|_, root| root.find(&behind_page)?.frame.as_ref().map(|frame| frame.y))
    }

    fn switch_to(&self, service: &str) -> Step<()> {
        let closed = wait_until("the content area", UI, || self.page_top())?;
        self.press("the source switcher", &is_switcher)?;
        wait_until("the page to make room for the tray", UI, || {
            Ok(self.page_top()?.filter(|open| *open > closed))
        })?;
        self.press(&format!("the {service} tile"), &|node| {
            is_tile(node, service)
        })?;
        wait_until("the switcher to name the service", UI, || {
            self.read(|_, root| {
                root.find(&|node| is_switcher(node) && named(node, &|name| name.contains(service)))
                    .map(|_| ())
            })
        })
    }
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
        outcome = shell
            .switch_to(service)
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
