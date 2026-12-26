//! Loopback stream server: plays one file of a torrent to the local player over HTTP range requests.
//!
//!   playright-stream-server --cache-dir <dir>
//!
//! Control is JSON lines on stdin (one request per line, each with a numeric `id`), answers are JSON lines on stdout.
//! The first stdout line is `{"ready":true,"port":N}`. Requests:
//!
//!   {"id":1,"cmd":"open","infoHash":"<40 hex>","fileIdx":0|null,"trackers":["udp://…"]}
//!       -> {"id":1,"ok":{"lease":"<64 hex>","fileName":"…","length":N}}
//!   {"id":2,"cmd":"revoke","lease":"…"}          -> {"id":2,"ok":{}}
//!   {"id":3,"cmd":"shutdown"}                     -> the process exits
//!
//! Errors: {"id":n,"error":{"code":"…","message":"…"}}. The process exits when stdin closes.
//!
//! The HTTP side listens on 127.0.0.1 with a random port and serves only `GET`/`HEAD /s/<lease>`. A lease is 256 random
//! bits and is the only way to reach a file. A request carrying an `Origin` header (any web page, including one inside
//! a local web view) is refused, as is any `Host` other than `127.0.0.1:<port>`. No CORS, no listing, no other path.
//! Files are written under the cache directory and deleted when their last lease is revoked; a file the disk
//! has no room for is refused.

use std::collections::{HashMap, HashSet};
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context};
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ListenerOptions, Session, SessionOptions,
};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, Semaphore};

const MAX_HEAD: usize = 16 * 1024;
const HEAD_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_CONNECTIONS: usize = 16;
const MAX_TRACKERS: usize = 64;
/// Loopback streaming buffer: 256 KiB slashes read/write syscall overhead on high-bitrate 4K streams.
const STREAM_BUF_BYTES: usize = 256 * 1024;
/// How long resolving a magnet may take before `open` fails.
const OPEN_TIMEOUT: Duration = Duration::from_secs(180);

type Handle = Arc<librqbit::ManagedTorrent>;

struct LeaseEntry {
    info_hash: String,
    handle: Handle,
    file_id: usize,
    length: u64,
    file_name: String,
}

struct State {
    /// Created on the first `open`: no DHT, peer listener or tracker socket exists before a torrent is asked for.
    session: tokio::sync::OnceCell<Arc<Session>>,
    cache_dir: PathBuf,
    port: u16,
    leases: Mutex<HashMap<String, Arc<LeaseEntry>>>,
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("stream-server: {e:#}");
        std::process::exit(1);
    }
}

struct Args {
    cache_dir: PathBuf,
}

fn parse_args() -> anyhow::Result<Args> {
    let mut cache_dir = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--cache-dir" => cache_dir = args.next().map(PathBuf::from),
            "--version" => {
                println!("{}", json!({ "version": env!("CARGO_PKG_VERSION") }));
                std::process::exit(0);
            }
            other => bail!("unknown argument {other}"),
        }
    }
    let cache_dir = cache_dir.context("--cache-dir is required")?;
    if !cache_dir.is_absolute() {
        bail!("--cache-dir must be absolute");
    }
    Ok(Args { cache_dir })
}

async fn run() -> anyhow::Result<()> {
    let args = parse_args()?;
    std::fs::create_dir_all(&args.cache_dir)?;
    // Anything left by an earlier run is stale: no lease can name it any more.
    clear_dir(&args.cache_dir);

    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let state = Arc::new(State {
        session: tokio::sync::OnceCell::new(),
        cache_dir: args.cache_dir.clone(),
        port,
        leases: Mutex::new(HashMap::new()),
    });

    let http_state = state.clone();
    tokio::spawn(async move { serve_http(listener, http_state).await });

    let out = Arc::new(Mutex::new(tokio::io::stdout()));
    write_line(&out, json!({ "ready": true, "port": port })).await;

    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        match req.get("cmd").and_then(Value::as_str) {
            Some("shutdown") => break,
            Some("open") => {
                let state = state.clone();
                let out = out.clone();
                tokio::spawn(async move {
                    let answer = match tokio::time::timeout(OPEN_TIMEOUT, open(&state, &req)).await
                    {
                        Ok(Ok(ok)) => json!({ "id": id, "ok": ok }),
                        Ok(Err(e)) => error(&id, "open_failed", &e.to_string()),
                        Err(_) => error(
                            &id,
                            "open_timeout",
                            "no peers delivered the torrent metadata in time",
                        ),
                    };
                    write_line(&out, answer).await;
                });
            }
            Some("revoke") => {
                let lease = req
                    .get("lease")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                revoke(&state, &lease).await;
                write_line(&out, json!({ "id": id, "ok": {} })).await;
            }
            _ => write_line(&out, error(&id, "unknown_command", "unknown command")).await,
        }
    }

    // stdin closed or shutdown: drop every torrent and its files, then leave.
    let hashes: HashSet<String> = state
        .leases
        .lock()
        .await
        .values()
        .map(|l| l.info_hash.clone())
        .collect();
    for hash in hashes {
        delete_torrent(&state, &hash).await;
    }
    if let Some(session) = state.session.get() {
        session.stop().await;
    }
    clear_dir(&args.cache_dir);
    Ok(())
}

async fn session(state: &State) -> anyhow::Result<&Arc<Session>> {
    state
        .session
        .get_or_try_init(|| async {
            // Dual-stack first; a machine with IPv6 disabled gets an IPv4-only session instead of none.
            match Session::new_with_opts(state.cache_dir.clone(), session_options(false)).await {
                Ok(s) => Ok(s),
                Err(_) => Session::new_with_opts(state.cache_dir.clone(), session_options(true))
                    .await
                    .context("torrent session"),
            }
        })
        .await
}

fn session_options(ipv4_only: bool) -> SessionOptions {
    let defaults = ListenerOptions::default();
    let listen = ListenerOptions {
        enable_upnp_port_forwarding: false,
        ipv4_only,
        listen_addr: if ipv4_only {
            (std::net::Ipv4Addr::UNSPECIFIED, 0).into()
        } else {
            defaults.listen_addr
        },
        ..defaults
    };
    // DHT on (most add-on torrents rely on it), nothing persisted between runs, no UPnP port mapping.
    SessionOptions {
        dht: Some(librqbit::DhtSessionConfig {
            bootstrap_addrs: None,
            port: None,
            persistence: None,
        }),
        persistence: None,
        fastresume: false,
        ipv4_only,
        listen: Some(listen),
        ..SessionOptions::default()
    }
}

fn error(id: &Value, code: &str, message: &str) -> Value {
    json!({ "id": id, "error": { "code": code, "message": message } })
}

async fn write_line(out: &Arc<Mutex<tokio::io::Stdout>>, value: Value) {
    let mut line = value.to_string();
    line.push('\n');
    let mut out = out.lock().await;
    let written = match out.write_all(line.as_bytes()).await {
        Ok(()) => out.flush().await,
        Err(e) => Err(e),
    };
    if let Err(e) = written {
        eprintln!("stream-server: could not write an answer: {e}");
    }
}

/// Removes one entry of the cache. A directory tree goes through `rightkit_fs`, and any part of it that is kept
/// (a child that could not be removed) is an error, not a silent success.
fn remove_entry(path: &Path) -> anyhow::Result<()> {
    if path.is_dir() {
        let report = rightkit_fs::remove_tree(path, &rightkit_fs::RemoveOptions::new())
            .with_context(|| format!("remove {}", path.display()))?;
        if report.retained > 0 {
            bail!(
                "{} entries kept in {}: could not remove them",
                report.retained,
                path.display()
            );
        }
        Ok(())
    } else {
        std::fs::remove_file(path).with_context(|| format!("remove {}", path.display()))
    }
}

fn clear_dir(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if let Err(e) = remove_entry(&entry.path()) {
            eprintln!("stream-server: could not clear the cache: {e:#}");
        }
    }
}

fn random_hex(bytes: usize) -> anyhow::Result<String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).map_err(|e| anyhow!("random: {e}"))?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

/// A 40-character hex info hash, lower-cased.
fn valid_info_hash(v: &str) -> Option<String> {
    (v.len() == 40 && v.bytes().all(|b| b.is_ascii_hexdigit())).then(|| v.to_ascii_lowercase())
}

/// Tracker URLs as add-ons give them (`tracker:udp://…` is Stremio's form); `dht:` hints and anything that is not
/// udp, http or https are dropped.
fn clean_trackers(raw: &[Value]) -> Vec<String> {
    raw.iter()
        .filter_map(Value::as_str)
        .map(|t| t.strip_prefix("tracker:").unwrap_or(t))
        .filter(|t| {
            t.len() <= 512
                && !t.chars().any(|c| c.is_control() || c.is_whitespace())
                && ["udp://", "http://", "https://"]
                    .iter()
                    .any(|s| t.starts_with(s))
        })
        .take(MAX_TRACKERS)
        .map(str::to_owned)
        .collect()
}

fn magnet(info_hash: &str, trackers: &[String]) -> String {
    let mut m = format!("magnet:?xt=urn:btih:{info_hash}");
    for t in trackers {
        m.push_str("&tr=");
        m.push_str(&percent_encode(t));
    }
    m
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Left free on the disk, whatever plays.
const KEEP_FREE: u64 = 2 * GB;
const GB: u64 = 1_000_000_000;

/// The whole file is on the disk while it plays, and is deleted when playback stops.
fn room_for(length: u64, free: u64) -> anyhow::Result<()> {
    let needed = length.saturating_add(KEEP_FREE);
    if needed > free {
        bail!(
            "Not enough disk space. This stream needs {} GB free while it plays, and there is {} GB.",
            needed.div_ceil(GB),
            free / GB
        );
    }
    Ok(())
}

async fn open(state: &Arc<State>, req: &Value) -> anyhow::Result<Value> {
    let info_hash = req
        .get("infoHash")
        .and_then(Value::as_str)
        .and_then(valid_info_hash)
        .ok_or_else(|| anyhow!("infoHash must be 40 hex characters"))?;
    let file_idx = match req.get("fileIdx") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_u64()
                .ok_or_else(|| anyhow!("fileIdx must be a number"))? as usize,
        ),
    };
    let trackers = clean_trackers(
        req.get("trackers")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]),
    );

    let add = AddTorrentOptions {
        paused: file_idx.is_none(),
        only_files: file_idx.map(|i| vec![i]),
        overwrite: true,
        trackers: if trackers.is_empty() {
            None
        } else {
            Some(trackers.clone())
        },
        ..Default::default()
    };
    let session = session(state).await?;
    let response = session
        .add_torrent(
            AddTorrent::from_url(magnet(&info_hash, &trackers)),
            Some(add),
        )
        .await?;
    let handle = match response {
        AddTorrentResponse::Added(_, h) | AddTorrentResponse::AlreadyManaged(_, h) => h,
        AddTorrentResponse::ListOnly(_) => bail!("torrent was not added"),
    };

    let files: Vec<(String, u64)> = handle.with_metadata(|m| {
        m.file_infos
            .iter()
            .map(|f| {
                let name = f
                    .relative_filename
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                (name, f.len)
            })
            .collect()
    })?;
    let file_id = match file_idx {
        Some(i) if i < files.len() => i,
        Some(_) => bail!("fileIdx is out of range"),
        // No index from the add-on: the largest file is the film.
        None => files
            .iter()
            .enumerate()
            .max_by_key(|(_, (_, len))| *len)
            .map(|(i, _)| i)
            .ok_or_else(|| anyhow!("torrent has no files"))?,
    };
    let (file_name, length) = files[file_id].clone();
    if let Err(refusal) = fs4::available_space(&state.cache_dir)
        .map_err(anyhow::Error::from)
        .and_then(|free| room_for(length, free))
    {
        delete_torrent_handle(state, &handle).await;
        return Err(refusal);
    }
    if file_idx.is_none() {
        let only: HashSet<usize> = [file_id].into_iter().collect();
        session.update_only_files(&handle, &only).await?;
        session.unpause(&handle).await?;
    }

    let lease = random_hex(32)?;
    state.leases.lock().await.insert(
        lease.clone(),
        Arc::new(LeaseEntry {
            info_hash,
            handle,
            file_id,
            length,
            file_name: file_name.clone(),
        }),
    );
    Ok(json!({ "lease": lease, "fileName": file_name, "length": length }))
}

async fn revoke(state: &Arc<State>, lease: &str) {
    let removed = state.leases.lock().await.remove(lease);
    let Some(entry) = removed else { return };
    let still_used = state
        .leases
        .lock()
        .await
        .values()
        .any(|l| l.info_hash == entry.info_hash);
    if !still_used {
        delete_torrent(state, &entry.info_hash).await;
    }
}

async fn delete_torrent(state: &Arc<State>, info_hash: &str) {
    let (Some(session), Ok(id)) = (
        state.session.get(),
        <librqbit::dht::Id20 as std::str::FromStr>::from_str(info_hash),
    ) else {
        return;
    };
    if let Err(e) = session.delete(id.into(), true).await {
        eprintln!("stream-server: could not delete a torrent: {e:#}");
    }
}

async fn delete_torrent_handle(state: &Arc<State>, handle: &Handle) {
    if let Some(session) = state.session.get() {
        if let Err(e) = session.delete(handle.info_hash().into(), true).await {
            eprintln!("stream-server: could not delete a torrent: {e:#}");
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// HTTP
// ---------------------------------------------------------------------------------------------------------------

async fn serve_http(listener: TcpListener, state: Arc<State>) {
    let permits = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    loop {
        let Ok((socket, peer)) = listener.accept().await else {
            continue;
        };
        if !peer.ip().is_loopback() {
            continue;
        }
        let Ok(permit) = permits.clone().acquire_owned().await else {
            continue;
        };
        let state = state.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket, &state).await {
                eprintln!("stream-server: connection ended with an error: {e:#}");
            }
            drop(permit);
        });
    }
}

#[derive(Debug, PartialEq)]
struct Head {
    method: String,
    path: String,
    headers: HashMap<String, String>,
}

/// Parses a request head (everything before the blank line). Duplicate headers keep the first value, except that
/// a duplicate `Host`, `Origin` or `Range` makes the request invalid.
fn parse_head(text: &str) -> Option<Head> {
    let mut lines = text.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_owned();
    let path = first.next()?.to_owned();
    let version = first.next()?;
    if first.next().is_some() || !version.starts_with("HTTP/1.") {
        return None;
    }
    let mut headers = HashMap::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, value) = line.split_once(':')?;
        let name = name.trim().to_ascii_lowercase();
        if name.is_empty() || name.contains(' ') {
            return None;
        }
        let value = value.trim().to_owned();
        if headers.contains_key(&name) {
            if matches!(name.as_str(), "host" | "origin" | "range") {
                return None;
            }
            continue;
        }
        headers.insert(name, value);
    }
    Some(Head {
        method,
        path,
        headers,
    })
}

#[derive(Debug, PartialEq)]
enum RangeSpec {
    Full,
    Part(u64, u64),
    Unsatisfiable,
}

/// One `bytes=` range against a file of `len` bytes. Multiple ranges are not served (the whole file is).
fn parse_range(header: Option<&String>, len: u64) -> RangeSpec {
    let Some(h) = header else {
        return RangeSpec::Full;
    };
    let Some(spec) = h.trim().strip_prefix("bytes=") else {
        return RangeSpec::Full;
    };
    if spec.contains(',') {
        return RangeSpec::Full;
    }
    let Some((a, b)) = spec.split_once('-') else {
        return RangeSpec::Unsatisfiable;
    };
    let (a, b) = (a.trim(), b.trim());
    if len == 0 {
        return RangeSpec::Unsatisfiable;
    }
    if a.is_empty() {
        let Ok(n) = b.parse::<u64>() else {
            return RangeSpec::Unsatisfiable;
        };
        if n == 0 {
            return RangeSpec::Unsatisfiable;
        }
        return RangeSpec::Part(len.saturating_sub(n), len - 1);
    }
    let Ok(start) = a.parse::<u64>() else {
        return RangeSpec::Unsatisfiable;
    };
    if start >= len {
        return RangeSpec::Unsatisfiable;
    }
    let end = if b.is_empty() {
        len - 1
    } else {
        match b.parse::<u64>() {
            Ok(e) if e >= start => e.min(len - 1),
            _ => return RangeSpec::Unsatisfiable,
        }
    };
    RangeSpec::Part(start, end)
}

/// Why a request is refused before any file is touched, or the lease it names.
#[derive(Debug, PartialEq)]
enum Verdict {
    Refuse(u16, &'static str),
    Lease(String),
}

fn check(head: &Head, port: u16) -> Verdict {
    if head.headers.contains_key("origin") {
        return Verdict::Refuse(403, "Forbidden");
    }
    let expected_host = format!("127.0.0.1:{port}");
    if head.headers.get("host").map(String::as_str) != Some(expected_host.as_str()) {
        return Verdict::Refuse(403, "Forbidden");
    }
    if head.method != "GET" && head.method != "HEAD" {
        return Verdict::Refuse(405, "Method Not Allowed");
    }
    match head.path.strip_prefix("/s/") {
        Some(lease)
            if lease.len() == 64
                && lease
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) =>
        {
            Verdict::Lease(lease.to_owned())
        }
        _ => Verdict::Refuse(404, "Not Found"),
    }
}

async fn read_head(socket: &mut TcpStream) -> anyhow::Result<String> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    loop {
        let n = socket.read(&mut chunk).await?;
        if n == 0 {
            bail!("closed");
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            buf.truncate(end);
            return Ok(String::from_utf8(buf)?);
        }
        if buf.len() > MAX_HEAD {
            bail!("head too large");
        }
    }
}

async fn respond(
    socket: &mut TcpStream,
    status: u16,
    reason: &str,
    extra: &[(&str, String)],
) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {status} {reason}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n");
    for (k, v) in extra {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    if !extra
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("content-length"))
    {
        head.push_str("Content-Length: 0\r\n");
    }
    head.push_str("\r\n");
    socket.write_all(head.as_bytes()).await
}

fn content_type(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    match lower.rsplit('.').next() {
        Some("mkv") => "video/x-matroska",
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("avi") => "video/x-msvideo",
        Some("ts") => "video/mp2t",
        Some("mov") => "video/quicktime",
        _ => "application/octet-stream",
    }
}

async fn handle_connection(mut socket: TcpStream, state: &Arc<State>) -> anyhow::Result<()> {
    let text = match tokio::time::timeout(HEAD_TIMEOUT, read_head(&mut socket)).await {
        Ok(Ok(t)) => t,
        _ => return Ok(()),
    };
    let Some(head) = parse_head(&text) else {
        respond(&mut socket, 400, "Bad Request", &[]).await?;
        return Ok(());
    };
    let lease = match check(&head, state.port) {
        Verdict::Refuse(code, reason) => {
            respond(&mut socket, code, reason, &[]).await?;
            return Ok(());
        }
        Verdict::Lease(l) => l,
    };
    let entry = state.leases.lock().await.get(&lease).cloned();
    let Some(entry) = entry else {
        respond(&mut socket, 404, "Not Found", &[]).await?;
        return Ok(());
    };
    let len = entry.length;
    let ctype = content_type(&entry.file_name);
    let (status, reason, start, end) = match parse_range(head.headers.get("range"), len) {
        RangeSpec::Full => (200, "OK", 0, len.saturating_sub(1)),
        RangeSpec::Part(a, b) => (206, "Partial Content", a, b),
        RangeSpec::Unsatisfiable => {
            respond(
                &mut socket,
                416,
                "Range Not Satisfiable",
                &[("Content-Range", format!("bytes */{len}"))],
            )
            .await?;
            return Ok(());
        }
    };
    let count = if len == 0 { 0 } else { end - start + 1 };
    let mut headers = vec![
        ("Content-Type", ctype.to_owned()),
        ("Accept-Ranges", "bytes".to_owned()),
        ("Content-Length", count.to_string()),
    ];
    if status == 206 {
        headers.push(("Content-Range", format!("bytes {start}-{end}/{len}")));
    }
    respond(&mut socket, status, reason, &headers).await?;
    if head.method == "HEAD" || count == 0 {
        return Ok(());
    }
    if let Err(e) = socket.set_nodelay(true) {
        eprintln!("stream-server: set_nodelay: {e}");
    }
    let mut stream = entry.handle.clone().stream(entry.file_id).await?;
    stream.seek(SeekFrom::Start(start)).await?;
    let mut buffered = BufReader::with_capacity(STREAM_BUF_BYTES, stream.take(count));
    tokio::io::copy_buf(&mut buffered, &mut socket).await?;
    socket.shutdown().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(raw: &str) -> Head {
        parse_head(raw).expect("valid head")
    }

    // rk-test: pure
    #[test]
    fn web_origins_and_foreign_hosts_are_refused() {
        let lease = "a".repeat(64);
        let ok = head(&format!(
            "GET /s/{lease} HTTP/1.1\r\nHost: 127.0.0.1:4000\r\nRange: bytes=0-"
        ));
        assert_eq!(check(&ok, 4000), Verdict::Lease(lease.clone()));

        let origin = head(&format!(
            "GET /s/{lease} HTTP/1.1\r\nHost: 127.0.0.1:4000\r\nOrigin: https://evil.example"
        ));
        assert_eq!(check(&origin, 4000), Verdict::Refuse(403, "Forbidden"));
        let null_origin = head(&format!(
            "GET /s/{lease} HTTP/1.1\r\nHost: 127.0.0.1:4000\r\nOrigin: null"
        ));
        assert_eq!(check(&null_origin, 4000), Verdict::Refuse(403, "Forbidden"));

        for host in [
            "localhost:4000",
            "127.0.0.1:4001",
            "127.0.0.1",
            "evil.example",
        ] {
            let h = head(&format!("GET /s/{lease} HTTP/1.1\r\nHost: {host}"));
            assert_eq!(check(&h, 4000), Verdict::Refuse(403, "Forbidden"), "{host}");
        }
        let no_host = head(&format!("GET /s/{lease} HTTP/1.1"));
        assert_eq!(check(&no_host, 4000), Verdict::Refuse(403, "Forbidden"));

        let post = head(&format!("POST /s/{lease} HTTP/1.1\r\nHost: 127.0.0.1:4000"));
        assert_eq!(
            check(&post, 4000),
            Verdict::Refuse(405, "Method Not Allowed")
        );
        for path in [
            "/",
            "/s/",
            "/s/../etc",
            "/s/ABC",
            &format!("/s/{lease}/x"),
            &format!("/s/{lease}?x"),
        ] {
            let h = head(&format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:4000"));
            assert_eq!(check(&h, 4000), Verdict::Refuse(404, "Not Found"), "{path}");
        }
        // Two Host or Origin headers are a malformed request.
        assert!(parse_head("GET / HTTP/1.1\r\nHost: a\r\nHost: b").is_none());
        assert!(parse_head("GET / HTTP/1.1\r\nOrigin: a\r\norigin: b").is_none());
        assert!(parse_head("GET / FTP/1.0").is_none());
    }

    // rk-test: pure
    #[test]
    fn ranges() {
        let r = |s: &str| parse_range(Some(&s.to_owned()), 1000);
        assert_eq!(parse_range(None, 1000), RangeSpec::Full);
        assert_eq!(r("bytes=0-"), RangeSpec::Part(0, 999));
        assert_eq!(r("bytes=100-199"), RangeSpec::Part(100, 199));
        assert_eq!(r("bytes=900-5000"), RangeSpec::Part(900, 999));
        assert_eq!(r("bytes=-100"), RangeSpec::Part(900, 999));
        assert_eq!(r("bytes=-5000"), RangeSpec::Part(0, 999));
        assert_eq!(r("bytes=1000-"), RangeSpec::Unsatisfiable);
        assert_eq!(r("bytes=5-4"), RangeSpec::Unsatisfiable);
        assert_eq!(r("bytes=-0"), RangeSpec::Unsatisfiable);
        assert_eq!(r("bytes=x-"), RangeSpec::Unsatisfiable);
        assert_eq!(r("bytes=0-1,5-6"), RangeSpec::Full);
        assert_eq!(r("items=0-1"), RangeSpec::Full);
    }

    // rk-test: pure
    #[test]
    fn inputs_are_validated() {
        assert_eq!(valid_info_hash(&"AB".repeat(20)), Some("ab".repeat(20)));
        assert_eq!(valid_info_hash("abc"), None);
        assert_eq!(valid_info_hash(&"zz".repeat(20)), None);
        let trackers = clean_trackers(&[
            json!("tracker:udp://tracker.example:80/announce"),
            json!("dht:abcdef"),
            json!("https://t.example/announce"),
            json!("file:///etc/passwd"),
            json!("udp://a b"),
            json!(5),
        ]);
        assert_eq!(
            trackers,
            vec![
                "udp://tracker.example:80/announce",
                "https://t.example/announce"
            ]
        );
        let m = magnet(&"ab".repeat(20), &trackers);
        assert!(m.starts_with("magnet:?xt=urn:btih:abab"));
        assert!(m.contains("&tr=udp%3A%2F%2Ftracker.example%3A80%2Fannounce"));
    }

    // rk-test: pure
    #[test]
    fn content_types() {
        assert_eq!(content_type("Film.MKV"), "video/x-matroska");
        assert_eq!(content_type("a.mp4"), "video/mp4");
        assert_eq!(content_type("noext"), "application/octet-stream");
    }

    // rk-test: pure
    #[test]
    fn a_film_plays_when_the_disk_has_room_and_says_how_much_it_needs_when_not() {
        assert!(room_for(30 * GB, 32 * GB).is_ok());
        let refusal = room_for(18_520_000_000, 9 * GB).unwrap_err().to_string();
        assert!(refusal.contains("needs 21 GB free") && refusal.contains("there is 9 GB"));
    }
}
