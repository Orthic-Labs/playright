//! J-007: a stream add-on installs, and its free film plays in Stream's own player: direct, then as a torrent after the
//! consent prompt, then with a service page open behind it.
//! Nothing is heard. mpv is outside the web view's mute, so a clip with no audio track plays first, the volume goes to 0
//! in it, and the film loads into that same player.
use std::path::Path;
use std::time::Duration;

use playright_qa_e2e::shell::{is_provider, named, shows, Shell};
use playright_qa_e2e::*;
use rightkit_qa::harness::Scenario;

const ADDON: &str = "https://raw.githubusercontent.com/Orthic-Labs/stream/2c459c9d90a8ba1f93e769b43271faa5640537ed/qa-e2e/addon/manifest.json";
const FILM: &str = "Big Buck Bunny";
const ADDONS_TAB: &str = "[data-testid=\"nav-addons\"]";
const STREMIO: &str = "[data-testid=\"provider-stremio\"]";
/// The test film and nothing else: other add-ons list films nobody here may play.
const QA_POSTER: &str = "[data-testid=\"home\"] [data-meta-id=\"prtest-bbb\"]";
const DETAIL: &str = "[data-testid=\"detail\"]";
const PLAYER: &str = "[data-testid=\"player\"]";
const PLAY_PAUSE: &str = "[data-testid=\"play-pause\"]";
const VOLUME: &str = "[data-testid=\"player\"] input[aria-label=\"Volume\"]";
/// Where three jumps of 30 seconds end, past the point where a title is worth resuming.
const SOUGHT: u64 = 90;
/// A torrent finds its peers first.
const PEERS: Duration = Duration::from_secs(150);

fn stream(name: &str) -> Step<String> {
    let at = match name {
        "Silent" => 1,
        "Direct" => 2,
        "Torrent" => 3,
        other => return Err(format!("no stream {other}")),
    };
    Ok(format!(
        "[data-testid=\"detail\"] .pr-stream-list li:nth-child({at}) [data-testid=\"stream\"]"
    ))
}

fn seconds(clock: &str) -> Option<u64> {
    clock.trim().split(':').try_fold(0u64, |total, part| {
        part.parse::<u64>().ok().map(|n| total * 60 + n)
    })
}

/// "0:12 / 9:56" as (12, 596).
fn times(text: &str) -> Option<(u64, u64)> {
    let (at, of) = text.split_once('/')?;
    Some((seconds(at)?, seconds(of)?))
}

/// The controls hide after 3 s of playback; any key brings them back, and the player gives this one no other meaning.
fn show_controls(app: &App) -> Step<()> {
    must("show the controls", app.key("F9", None))
}

fn wait_past(app: &App, second: u64, of_at_least: u64, limit: Duration) -> Step<(u64, u64)> {
    let what = format!("the film to pass {second} s");
    wait_until(&what, limit, || {
        show_controls(app)?;
        let shown = app.text_of(".pr-time").unwrap_or_default();
        let failed = app.text_of(".pr-notice.rk-notice--bad").unwrap_or_default();
        if failed.is_empty() {
            Ok(times(&shown).filter(|(at, of)| *at >= second && *of >= of_at_least))
        } else {
            Err(format!("the player says: {failed}"))
        }
    })
}

fn open_film(app: &App) -> Step<()> {
    app.press(STREMIO)?;
    app.wait_present(QA_POSTER)?;
    app.press(QA_POSTER)?;
    app.wait_present(DETAIL)?;
    app.wait_present("[data-testid=\"how-picked\"]")?;
    app.press("[data-testid=\"how-picked\"]")?;
    app.press("[data-testid=\"all-sources\"]")?;
    app.wait_present(&stream("Torrent")?)
}

/// The silent clip, with the volume brought to 0.
fn silence(app: &App) -> Step<()> {
    app.press(&stream("Silent")?)?;
    app.wait_present(PLAYER)?;
    wait_past(app, 1, 5, UI)?;
    app.press(VOLUME)?;
    must("volume to 0", app.key("Home", None))?;
    app.wait_ui(
        WaitSpec::new(
            rightkit_qa::owner::WaitTarget::One(Locator::css(VOLUME)),
            rightkit_qa::owner::WaitState::Value,
        )
        .equals(serde_json::json!("0")),
    )
}

fn label(app: &App, css: &str) -> Step<String> {
    let found = must("read a control", app.dom_one(&Locator::css(css), None))?;
    Ok(found.attr("aria-label").unwrap_or_default().to_owned())
}

fn wait_label(app: &App, css: &str, says: &str) -> Step<()> {
    wait_until(&format!("{css} to say {says}"), UI, || {
        Ok((label(app, css)? == says).then_some(()))
    })
}

fn cache_files() -> Step<usize> {
    fn count(dir: &Path) -> usize {
        std::fs::read_dir(dir).map_or(0, |entries| {
            entries
                .flatten()
                .map(|entry| {
                    if entry.path().is_dir() {
                        count(&entry.path())
                    } else {
                        1
                    }
                })
                .sum()
        })
    }
    Ok(count(&data_root()?.join("stream-cache")))
}

fn direct(app: &App) -> Step<()> {
    app.press(&stream("Direct")?)?;
    app.wait_present(PLAYER)?;
    let (_, length) = wait_past(app, 3, 60, UI)?;
    if app.count(".pr-video-note")? > 0 {
        return Err("the film plays in a separate window, not inside Stream".to_owned());
    }
    for past in [30, 60, 90] {
        app.press("[aria-label=\"Forward 30 seconds\"]")?;
        wait_past(app, past, 60, UI)?;
    }
    let (at, _) = wait_past(app, SOUGHT, 60, UI)?;
    app.press(PLAY_PAUSE)?;
    wait_label(app, PLAY_PAUSE, "Play")?;
    app.press(PLAY_PAUSE)?;
    wait_label(app, PLAY_PAUSE, "Pause")?;
    app.press("[data-testid=\"open-subtitles\"]")?;
    app.wait_present(".pr-panel")?;
    println!(
        "[stremio] direct: played, sought to {at} s of {length} s, paused and resumed; panel: {}",
        app.text_of(".pr-panel")?
    );
    app.press("[data-testid=\"open-subtitles\"]")
}

fn torrent(app: &App) -> Step<()> {
    app.press(&stream("Torrent")?)?;
    app.wait_present("[data-testid=\"p2p-allow\"]")?;
    app.press("[data-testid=\"p2p-allow\"]")?;
    // The same film goes on where the direct stream was paused.
    let (at, length) = wait_past(app, SOUGHT, 60, PEERS)?;
    app.press("[data-testid=\"open-quality\"]")?;
    if !app.text_of(".pr-panel")?.contains("peer-to-peer") {
        return Err("the player does not say the torrent is peer-to-peer".to_owned());
    }
    let cached = cache_files()?;
    app.press("[data-testid=\"player-back\"]")?;
    wait_until("the torrent's cache to be deleted", UI, || {
        Ok((cache_files()? == 0).then_some(()))
    })?;
    println!("[stremio] torrent: asked first, resumed and played at {at} s of {length} s, {cached} cached files deleted on stop");
    Ok(())
}

fn over_a_service(app: &App) -> Step<()> {
    app.press("[data-testid=\"provider-youtube\"]")?;
    let shell = Shell::of(app)?;
    wait_until("YouTube to open", UI, || {
        shell.read(|_, root| root.find(&|node| shows(node, "YouTube")).map(|_| ()))
    })?;
    shell.press("the Stremio button", &|node| is_provider(node, "Stremio"))?;
    shell.press("the film", &|node| {
        node.role == "button" && named(node, &|name| name.starts_with(FILM))
    })?;
    for step in ["How was this picked?", "Show all"] {
        shell.press(step, &|node| {
            node.role == "button" && named(node, &|name| name.starts_with(step))
        })?;
    }
    shell.press("the silent stream", &|node| {
        node.role == "button" && named(node, &|name| name.contains("Silent"))
    })?;
    wait_until("the clip to play after a service", UI, || {
        shell.read(|_, root| {
            // The clock is split into its texts, the position first.
            root.find(&|node| named(node, &|name| name.contains(':') && seconds(name).is_some()))
                .and_then(|node| seconds(node.name.as_deref()?))
                .filter(|at| *at >= 2)
                .map(|_| ())
        })
    })?;
    if shell
        .texts()?
        .iter()
        .any(|text| text.contains("Playing in the player window"))
    {
        return Err("after a service the film plays in a separate window".to_owned());
    }
    println!("[stremio] after a service page: plays inside Stream");
    Ok(())
}

fn stremio_scenario(sc: &Scenario, evidence: &Path) -> Step<()> {
    let mut app = must("launch the app", App::launch(sc))?;
    must("reach the main view", app.enter_main_view())?;
    app.press(ADDONS_TAB)?;
    app.wait_present("[data-testid=\"addon-url\"]")?;
    app.press("[data-testid=\"addon-url\"]")?;
    must("type the add-on", app.type_text(ADDON, None))?;
    app.press("[data-testid=\"addon-install\"]")?;
    wait_until("the add-on to be listed", UI, || {
        Ok(app
            .text_of(".pr-addon-list")?
            .contains("PlayRight QA")
            .then_some(()))
    })?;

    let mut played = Vec::new();
    let mut part = |name: &str, outcome: Step<()>| {
        if let Err(error) = outcome {
            must(
                "capture",
                app.screenshot_to(&evidence.join(format!("J-007-{name}.png")), None, None),
            )
            .err();
            played.push(format!("{name}: {error}"));
        }
    };
    let quiet = open_film(&app).and_then(|()| silence(&app));
    let is_quiet = quiet.is_ok();
    part("silent", quiet);
    if is_quiet {
        part("direct", open_film(&app).and_then(|()| direct(&app)));
        part("torrent", open_film(&app).and_then(|()| torrent(&app)));
        part(
            "continue",
            app.press(STREMIO)
                .and_then(|()| app.wait_present("[data-testid=\"resume-primary\"]")),
        );
        part("service", over_a_service(&app));
    }
    must("stop the app", app.stop_checked())?;
    if played.is_empty() {
        Ok(())
    } else {
        Err(played.join("; "))
    }
}

#[test]
fn a_stream_add_on_plays_direct_and_as_a_torrent() {
    let harness = harness().expect("the QA harness");
    let evidence = harness.evidence_root().to_path_buf();
    harness
        .scenario("journey J-007", "fast", &[PLATFORM], |sc: &Scenario| {
            check(stremio_scenario(sc, &evidence))
        })
        .require_ran();
}
