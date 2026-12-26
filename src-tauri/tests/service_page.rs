//! What a page in a service view can see of the app around it. The page is served from this machine and looks at its own
//! window: in the first page, the page after it and a popup there is nothing of Tauri's or RightKit's.
//! No test harness, because macOS wants the event loop on the main thread. It opens a web view, so it does nothing until it
//! is asked with `--run`. `--bare` leaves the app's guard out, to show what the page saw without it.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

use rightkit_content_views::{
    store_id, ContentViews, OriginPolicy, ProfileSlot, Rect, Url, ViewHooks, ViewSpec, ViewsConfig,
};

const PAGE: &str = include_str!("service_page.html");
const PAGES: [&str; 3] = ["/first", "/popup", "/second"];

/// Serve the page, and hand on what it reports together with the browser name its request carried.
fn answer(mut stream: TcpStream, reports: &Sender<serde_json::Value>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let (mut first, mut length, mut brands) = (String::new(), 0, None);
    reader.read_line(&mut first)?;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let Some((name, value)) = line.trim_end().split_once(": ") else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap_or(0),
            "sec-ch-ua" => brands = Some(value.to_owned()),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let page = if first.starts_with("POST /report") {
        if let Ok(mut report) = serde_json::from_slice::<serde_json::Value>(&body) {
            report["header"] = brands.into();
            if reports.send(report).is_err() {
                eprintln!("a report after the end");
            }
        }
        ""
    } else {
        PAGE
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let asked = |what: &str| std::env::args().any(|arg| arg == what);
    if !asked("--run") {
        println!("not run: it opens a web view; pass --run");
        return Ok(());
    }
    let bare = asked("--bare");
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    let (sender, reports) = std::sync::mpsc::channel();
    let (blocked_tx, blocked_rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if let Err(error) = answer(stream, &sender) {
                eprintln!("serve: {error}");
            }
        }
    });

    let profile = std::env::temp_dir().join(format!("stream-service-page-{}", std::process::id()));
    let mut builder = tauri::Builder::default().plugin(tauri_plugin_os::init());
    if !bare {
        builder = builder.plugin(playright::main_guard::plugin());
    }
    let app = builder
        .setup(move |app| {
            tauri::window::WindowBuilder::new(app, "main")
                .inner_size(800.0, 600.0)
                .visible(false)
                .build()?;
            let views = ContentViews::new(
                app.handle().clone(),
                ViewsConfig {
                    parent: "main".into(),
                    prefix: "svc-".into(),
                    popup_prefix: "popup-".into(),
                    max_popups: 3,
                },
                ViewHooks {
                    on_off_list: Arc::new(move |_key, url, _closed| {
                        if blocked_tx.send(url.to_string()).is_err() {
                            eprintln!("blocked after the end");
                        }
                    }),
                    ..ViewHooks::default()
                },
            );
            let target = Url::parse(&format!("http://127.0.0.1:{port}/first"))?;
            let initial_url = if bare {
                target
            } else {
                playright::main_guard::hold_first_page_for(views.label("a"), target);
                Url::parse("about:blank")?
            };
            views.create(
                ViewSpec {
                    key: "a".into(),
                    url: initial_url,
                    profile: ProfileSlot {
                        data_dir: profile,
                        store_id: store_id("service-page-test"),
                    },
                    allow: Arc::new(|url| url.host_str() == Some("127.0.0.1")),
                    policy: OriginPolicy::Enforce,
                    user_agent: None,
                    popup_title: "popup".into(),
                    background: Some(playright::services_hub::BACKGROUND),
                },
                Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 800.0,
                    height: 600.0,
                },
            )?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut seen: Vec<serde_json::Value> = Vec::new();
                while seen.len() < PAGES.len() {
                    match reports.recv_timeout(Duration::from_secs(20)) {
                        Ok(report) => seen.push(report),
                        Err(_) => break,
                    }
                }
                let blocked_url = blocked_rx.recv_timeout(Duration::from_secs(5)).ok();
                drop(views);
                let mut failed = 0;
                for page in PAGES {
                    let report = seen.iter().find(|report| report["page"] == page);
                    let clean = report.is_some_and(|report| {
                        report["host"].as_array().is_some_and(Vec::is_empty)
                            && report["messageHandlers"] == false
                    });
                    println!(
                        "{} {page} sees nothing of the app",
                        if clean { "pass" } else { "FAIL" }
                    );
                    failed += i32::from(!clean);
                    println!("REPORT {}", report.unwrap_or(&serde_json::Value::Null));
                }
                let off_list_blocked = blocked_url
                    .as_deref()
                    .is_some_and(|u| u.contains("blocked.example.invalid"));
                println!(
                    "{} off-list navigation blocked ({:?})",
                    if off_list_blocked { "pass" } else { "FAIL" },
                    blocked_url
                );
                failed += i32::from(!off_list_blocked);
                handle.exit(failed);
            });
            Ok(())
        })
        .build(tauri::test::mock_context(tauri::test::noop_assets()))?;
    #[cfg(target_os = "macos")]
    let app = {
        let mut app = app;
        app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
        app
    };
    app.run(|_, _| {});
    Ok(())
}
