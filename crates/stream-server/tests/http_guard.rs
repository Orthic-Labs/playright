//! Contract tests against the real sidecar: the ready line, the HTTP refusals, and exit when stdin closes.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::Stdio;
use std::sync::mpsc;
use std::time::Duration;

fn request(port: u16, raw: &str) -> std::io::Result<String> {
    let mut s = TcpStream::connect(("127.0.0.1", port))?;
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    s.write_all(raw.as_bytes())?;
    let mut out = String::new();
    // A read that ends early (the server closes after its answer) keeps what arrived; the assertions judge it.
    if let Err(e) = s.read_to_string(&mut out) {
        eprintln!("request read ended early: {e}");
    }
    Ok(out)
}

// rk-test: contract
#[test]
fn loopback_listener_refuses_web_origins_foreign_hosts_and_unknown_leases() {
    let dir = tempfile::tempdir().unwrap();
    let mut child =
        rightkit_child_process::command_std(env!("CARGO_BIN_EXE_playright-stream-server"))
            .arg("--cache-dir")
            .arg(dir.path())
            .arg("--cache-limit-bytes")
            .arg("1000000")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut ready = String::new();
    stdout.read_line(&mut ready).unwrap();
    let v: serde_json::Value = serde_json::from_str(&ready).unwrap();
    assert_eq!(v["ready"], true);
    let port = v["port"].as_u64().unwrap() as u16;
    let lease = "0".repeat(64);
    let host = format!("127.0.0.1:{port}");

    let r = request(
        port,
        &format!(
            "GET /s/{lease} HTTP/1.1\r\nHost: {host}\r\nOrigin: https://www.example.com\r\n\r\n"
        ),
    )
    .unwrap();
    assert!(r.starts_with("HTTP/1.1 403"), "{r}");
    assert!(!r.to_ascii_lowercase().contains("access-control"));
    let r = request(
        port,
        &format!("GET /s/{lease} HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
    )
    .unwrap();
    assert!(r.starts_with("HTTP/1.1 403"), "{r}");
    let r = request(
        port,
        &format!("GET /s/{lease} HTTP/1.1\r\nHost: {host}\r\n\r\n"),
    )
    .unwrap();
    assert!(r.starts_with("HTTP/1.1 404"), "{r}");
    let r = request(port, &format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n")).unwrap();
    assert!(r.starts_with("HTTP/1.1 404"), "{r}");
    let r = request(
        port,
        &format!("PUT /s/{lease} HTTP/1.1\r\nHost: {host}\r\n\r\n"),
    )
    .unwrap();
    assert!(r.starts_with("HTTP/1.1 405"), "{r}");
    let r = request(port, "garbage\r\n\r\n").unwrap();
    assert!(r.starts_with("HTTP/1.1 400"), "{r}");

    // A bad request on the control channel is answered, not fatal.
    let stdin = child.stdin.as_mut().unwrap();
    writeln!(stdin, r#"{{"id":7,"cmd":"open","infoHash":"nothex"}}"#).unwrap();
    stdin.flush().unwrap();
    let mut answer = String::new();
    stdout.read_line(&mut answer).unwrap();
    let a: serde_json::Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(a["id"], 7);
    assert_eq!(a["error"]["code"], "open_failed");

    // Closing stdin ends the process.
    drop(child.stdin.take());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        if let Err(e) = tx.send(child.wait()) {
            eprintln!("exit status not delivered: {e}");
        }
    });
    let status = rx.recv_timeout(Duration::from_secs(10));
    assert!(
        status.is_ok_and(|s| s.is_ok()),
        "did not exit after stdin closed"
    );
}
