//! The window read and pressed through its accessibility tree, for what the owner door cannot reach: once a service page
//! shares the main window the door has no webview window to answer for (see J-004), and it never sees the page itself.
//! Semantic presses only: they reach a hidden window and never move the pointer, the keyboard or the focus.
use rightkit_automation::{
    native, ActOptions, Action, Automation, Guard, Limits, NativePlatform, Node, Policy, Target,
    Tier,
};

use crate::{must, wait_until, App, Step, UI};

/// Deep enough for the shell and a service page beside it.
const LIMITS: Limits = Limits {
    max_depth: 40,
    max_nodes: 8000,
};

pub struct Shell {
    automation: Automation<NativePlatform>,
    target: Target,
}

pub fn named(node: &Node, says: &dyn Fn(&str) -> bool) -> bool {
    node.name.as_deref().is_some_and(says)
}

/// A provider's button in the title bar. Its name gains what the provider is doing: "SoundCloud, playing".
pub fn is_provider(node: &Node, provider: &str) -> bool {
    node.role == "button"
        && named(node, &|name| {
            name.strip_prefix(provider)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(", "))
        })
}

/// The title bar's "Open X in your browser" button is there only while X is the page showing.
pub fn shows(node: &Node, service: &str) -> bool {
    named(node, &|name| {
        name == format!("Open {service} in your browser")
    })
}

impl Shell {
    pub fn of(app: &App) -> Step<Shell> {
        let pid = i32::try_from(app.pid()).map_err(|error| error.to_string())?;
        let automation = native(Policy::new(Vec::<String>::new()));
        let found = automation
            .apps()
            .into_iter()
            .find(|found| found.pid == pid)
            .ok_or("the app is not visible to the accessibility tree")?;
        automation.policy().allow(&found.app_id);
        must("begin", automation.begin_session(pid, "playright-qa"))?;
        Ok(Shell {
            automation,
            target: Target::app(pid),
        })
    }

    pub fn read<T>(&self, pick: impl FnOnce(&str, &Node) -> Option<T>) -> Step<Option<T>> {
        let snapshot = self
            .automation
            .snapshot(self.target.clone(), LIMITS)
            .map_err(|error| format!("read the window: {error}"))?;
        Ok(pick(&snapshot.id, &snapshot.root))
    }

    pub fn press(&self, what: &str, is: &dyn Fn(&Node) -> bool) -> Step<()> {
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

    /// Every name and value in the window, the service page's text included.
    pub fn texts(&self) -> Step<Vec<String>> {
        fn walk(node: &Node, out: &mut Vec<String>) {
            out.extend(node.name.iter().chain(node.value.iter()).cloned());
            node.children.iter().for_each(|child| walk(child, out));
        }
        self.read(|_, root| {
            let mut out = Vec::new();
            walk(root, &mut out);
            out.retain(|text| !text.trim().is_empty());
            Some(out)
        })
        .map(Option::unwrap_or_default)
    }
}
