//! Supervisor and lease client for an on-demand loopback stream-server sidecar (gap G6).
//!
//! Nothing runs until the first [`StreamServer::lease`]. The sidecar is an owned child (`rightkit-child-process`):
//! contained, killed with its tree, never orphaned. It is spoken to over JSON lines on its stdin and stdout, never
//! over the network; the only network surface is its loopback HTTP listener, which serves a file only to a holder of
//! the 256-bit lease that names it, and refuses any request carrying a web `Origin` or a foreign `Host`.
//!
//! Lifetime: started for the first lease, a revoke of the last lease for a torrent cancels that transfer and deletes
//! its files, and with no lease for ten minutes the process is stopped. Dropping the supervisor stops it at once.
//!
//! The wire protocol is the sidecar's (see the stream-server sidecar's module docs): `{"ready":true,"port":N}` first,
//! then `{"id":n,"cmd":"open"|"revoke"|"shutdown",…}` requests answered by `{"id":n,"ok":…}` or `{"id":n,"error":…}`.
//!
//! A lease URL is a capability. Hand it to the player through its private control channel; never log it, never put
//! it on a command line, and never give it to a web page.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{ChildStdin, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use rightkit_child_process::{OwnedChild, OwnedCommand};
use serde_json::{json, Value};

/// With no lease for this long the sidecar is stopped.
pub const IDLE_STOP: Duration = Duration::from_secs(10 * 60);
const READY_TIMEOUT: Duration = Duration::from_secs(20);
/// Resolving a magnet can take minutes on a quiet swarm; the sidecar gives up at 180 s.
const OPEN_TIMEOUT: Duration = Duration::from_secs(200);
const REVOKE_TIMEOUT: Duration = Duration::from_secs(10);
const QUIT_GRACE: Duration = Duration::from_secs(3);
const REAPER_PERIOD: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamError {
    /// The sidecar binary could not be started or did not become ready.
    Launch(String),
    /// The input was refused before anything was sent (a malformed info hash, for example).
    Invalid(String),
    /// The sidecar answered with an error (`open_failed`, `open_timeout`, …).
    Failed { code: String, message: String },
    /// No answer in time.
    Timeout,
    /// The sidecar exited while the request was outstanding.
    Exited,
}

impl fmt::Display for StreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StreamError::Launch(e) => write!(f, "stream server could not start: {e}"),
            StreamError::Invalid(e) => write!(f, "refused: {e}"),
            StreamError::Failed { code, message } => write!(f, "{code}: {message}"),
            StreamError::Timeout => write!(f, "stream server did not answer in time"),
            StreamError::Exited => write!(f, "stream server exited"),
        }
    }
}

impl std::error::Error for StreamError {}

/// The right to read one file from the stream server.
#[derive(Clone, PartialEq, Eq)]
pub struct Lease {
    /// `http://127.0.0.1:<port>/s/<lease>`: hand it to the player only.
    pub url: String,
    /// The lease secret itself, used to revoke it.
    pub id: String,
    pub file_name: String,
    pub length: u64,
}

impl fmt::Debug for Lease {
    // The URL and id are capabilities; keep them out of logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lease")
            .field("file_name", &self.file_name)
            .field("length", &self.length)
            .finish_non_exhaustive()
    }
}

type Pending = Arc<Mutex<HashMap<u64, Sender<Result<Value, StreamError>>>>>;

struct Running {
    child: OwnedChild,
    stdin: ChildStdin,
    port: u16,
    pending: Pending,
}

impl Running {
    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Asks the sidecar to quit, waits up to the grace period, then kills its tree. The child is killed in every
    /// case, so the return value only tells the caller whether the request was delivered and the wait completed.
    fn stop(mut self) -> bool {
        let asked = writeln!(self.stdin, "{}", json!({ "id": 0, "cmd": "shutdown" }))
            .and_then(|()| self.stdin.flush())
            .is_ok();
        drop(self.stdin);
        let reaped = self.child.wait_then_kill(QUIT_GRACE).is_ok();
        fail_all(&self.pending, StreamError::Exited);
        asked && reaped
    }
}

struct Inner {
    running: Option<Running>,
    leases: HashSet<String>,
    idle_since: Instant,
}

/// The supervisor. Cheap to create; it starts nothing.
pub struct StreamServer {
    binary: PathBuf,
    cache_dir: PathBuf,
    cache_limit_bytes: u64,
    inner: Arc<Mutex<Inner>>,
    next_id: AtomicU64,
    /// Held while the reaper thread runs; dropping it with the supervisor wakes and ends the reaper.
    reaper_stop: Mutex<Option<Sender<()>>>,
}

impl StreamServer {
    /// `binary` is the staged sidecar (absolute path), `cache_dir` an app-private directory it may fill up to
    /// `cache_limit_bytes`.
    pub fn new(binary: PathBuf, cache_dir: PathBuf, cache_limit_bytes: u64) -> Self {
        Self {
            binary,
            cache_dir,
            cache_limit_bytes,
            inner: Arc::new(Mutex::new(Inner {
                running: None,
                leases: HashSet::new(),
                idle_since: Instant::now(),
            })),
            next_id: AtomicU64::new(1),
            reaper_stop: Mutex::new(None),
        }
    }

    /// Opens one file of a torrent for streaming, starting the sidecar if it is not running. `file_idx` `None`
    /// takes the largest file. Blocks until the torrent's metadata is known (up to about three minutes).
    pub fn lease(
        &self,
        info_hash: &str,
        file_idx: Option<u32>,
        trackers: &[String],
    ) -> Result<Lease, StreamError> {
        let hash = info_hash.to_ascii_lowercase();
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(StreamError::Invalid(
                "info hash must be 40 hex characters".into(),
            ));
        }
        let request =
            json!({ "cmd": "open", "infoHash": hash, "fileIdx": file_idx, "trackers": trackers });
        let (answer, port) = self.call(request, OPEN_TIMEOUT, true)?;
        let ok = answer;
        let id = ok
            .get("lease")
            .and_then(Value::as_str)
            .filter(|l| l.len() == 64 && l.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| StreamError::Failed {
                code: "bad_answer".into(),
                message: "no lease in the answer".into(),
            })?
            .to_owned();
        let lease = Lease {
            url: format!("http://127.0.0.1:{port}/s/{id}"),
            file_name: ok
                .get("fileName")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            length: ok.get("length").and_then(Value::as_u64).unwrap_or(0),
            id,
        };
        locked(&self.inner).leases.insert(lease.id.clone());
        Ok(lease)
    }

    /// Gives a lease back. The last lease of a torrent cancels its transfer and deletes its files. Returns whether
    /// the sidecar confirmed the revoke; `false` when the lease was already unknown or the sidecar did not confirm.
    pub fn revoke(&self, lease: &Lease) -> bool {
        let known = {
            let mut inner = locked(&self.inner);
            let known = inner.leases.remove(&lease.id);
            if inner.leases.is_empty() {
                inner.idle_since = Instant::now();
            }
            known
        };
        known
            && self
                .call(
                    json!({ "cmd": "revoke", "lease": lease.id }),
                    REVOKE_TIMEOUT,
                    false,
                )
                .is_ok()
    }

    /// Stops the sidecar now. Every lease becomes invalid.
    pub fn shutdown(&self) {
        let running = {
            let mut inner = locked(&self.inner);
            inner.leases.clear();
            inner.running.take()
        };
        if let Some(r) = running {
            // The stop outcome is not needed here: the child is killed whether or not the request got through.
            r.stop();
        }
    }

    pub fn is_running(&self) -> bool {
        locked(&self.inner)
            .running
            .as_mut()
            .is_some_and(Running::alive)
    }

    pub fn active_leases(&self) -> usize {
        locked(&self.inner).leases.len()
    }

    /// The sidecar's process id, for whole-tree measurements.
    pub fn pid(&self) -> Option<u32> {
        locked(&self.inner).running.as_ref().map(|r| r.child.id())
    }

    /// Sends one request and waits for its answer. Returns the answer and the HTTP port.
    fn call(
        &self,
        mut request: Value,
        timeout: Duration,
        start: bool,
    ) -> Result<(Value, u16), StreamError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        request["id"] = json!(id);
        let (tx, rx) = mpsc::channel();
        let port = {
            let mut inner = locked(&self.inner);
            let alive = inner.running.as_mut().is_some_and(Running::alive);
            if !alive {
                if let Some(dead) = inner.running.take() {
                    dead.stop();
                }
                if !start {
                    return Err(StreamError::Exited);
                }
                inner.running = Some(self.spawn()?);
                inner.leases.clear();
            }
            let Some(running) = inner.running.as_mut() else {
                return Err(StreamError::Exited);
            };
            locked(&running.pending).insert(id, tx);
            let line = format!("{request}\n");
            if running
                .stdin
                .write_all(line.as_bytes())
                .and_then(|_| running.stdin.flush())
                .is_err()
            {
                locked(&running.pending).remove(&id);
                return Err(StreamError::Exited);
            }
            running.port
        };
        // The lock is not held while waiting: opening one torrent never blocks a revoke of another.
        match rx.recv_timeout(timeout) {
            Ok(Ok(v)) => Ok((v, port)),
            Ok(Err(e)) => Err(e),
            Err(RecvTimeoutError::Timeout) => Err(StreamError::Timeout),
            Err(RecvTimeoutError::Disconnected) => Err(StreamError::Exited),
        }
    }

    fn spawn(&self) -> Result<Running, StreamError> {
        if !self.binary.is_absolute() || !self.binary.is_file() {
            return Err(StreamError::Launch(
                "binary is not an existing absolute path".into(),
            ));
        }
        self.ensure_reaper()?;
        std::fs::create_dir_all(&self.cache_dir).map_err(|e| StreamError::Launch(e.to_string()))?;
        let mut command = OwnedCommand::new(&self.binary);
        command
            .command_mut()
            .arg("--cache-dir")
            .arg(&self.cache_dir)
            .arg("--cache-limit-bytes")
            .arg(self.cache_limit_bytes.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        command.kill_on_parent_exit(true);
        let mut child = command
            .spawn()
            .map_err(|e| StreamError::Launch(e.to_string()))?;
        let stdin = child
            .take_stdin()
            .ok_or_else(|| StreamError::Launch("no stdin".into()))?;
        let stdout = child
            .take_stdout()
            .ok_or_else(|| StreamError::Launch("no stdout".into()))?;
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let (ready_tx, ready_rx) = mpsc::channel::<u16>();
        let reader_pending = pending.clone();
        thread::Builder::new()
            .name("rightkit-stream-reader".into())
            .spawn(move || read_answers(stdout, ready_tx, reader_pending))
            .map_err(|e| StreamError::Launch(e.to_string()))?;
        match ready_rx.recv_timeout(READY_TIMEOUT) {
            Ok(port) => Ok(Running {
                child,
                stdin,
                port,
                pending,
            }),
            Err(_) => {
                let detail = match child.terminate_tree() {
                    Ok(_) => "not ready in time".to_owned(),
                    Err(e) => {
                        format!("not ready in time; the sidecar tree could not be killed: {e}")
                    }
                };
                Err(StreamError::Launch(detail))
            }
        }
    }

    /// Starts the idle reaper the first time a sidecar starts. Its failure to start is an error for that start,
    /// not a silent loss of idle shutdown.
    fn ensure_reaper(&self) -> Result<(), StreamError> {
        let mut stop = locked(&self.reaper_stop);
        if stop.is_none() {
            let (stop_tx, stop_rx) = mpsc::channel::<()>();
            let weak = Arc::downgrade(&self.inner);
            thread::Builder::new()
                .name("rightkit-stream-reaper".into())
                .spawn(move || reaper(weak, stop_rx))
                .map_err(|e| StreamError::Launch(e.to_string()))?;
            *stop = Some(stop_tx);
        }
        Ok(())
    }
}

impl Drop for StreamServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Locks a mutex, reading through poison. The state behind these locks is kept consistent between operations, so a
/// panic elsewhere does not leave it half-written.
fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Hands an answer to its waiter. A waiter that already gave up (its timeout passed) has nobody left to reach, so
/// `false` is the normal outcome for a late answer; no other state depends on it.
fn deliver<T>(tx: &Sender<T>, value: T) -> bool {
    tx.send(value).is_ok()
}

fn fail_all(pending: &Pending, error: StreamError) {
    for (_, tx) in locked(pending).drain() {
        deliver(&tx, Err(error.clone()));
    }
}

/// One answer line from the sidecar.
#[derive(Debug, PartialEq)]
enum Answer {
    Ready(u16),
    Reply(u64, Result<Value, StreamError>),
    Ignore,
}

fn parse_answer(line: &str) -> Answer {
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
        return Answer::Ignore;
    };
    if v.get("ready").and_then(Value::as_bool) == Some(true) {
        return match v.get("port").and_then(Value::as_u64) {
            Some(p) if (1..=u16::MAX as u64).contains(&p) => Answer::Ready(p as u16),
            _ => Answer::Ignore,
        };
    }
    let Some(id) = v.get("id").and_then(Value::as_u64) else {
        return Answer::Ignore;
    };
    if let Some(ok) = v.get("ok") {
        return Answer::Reply(id, Ok(ok.clone()));
    }
    let err = v.get("error");
    let text = |k: &str| {
        err.and_then(|e| e.get(k))
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_owned()
    };
    Answer::Reply(
        id,
        Err(StreamError::Failed {
            code: text("code"),
            message: text("message"),
        }),
    )
}

fn read_answers(stdout: impl std::io::Read, ready: Sender<u16>, pending: Pending) {
    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        match parse_answer(&line) {
            Answer::Ready(port) => {
                deliver(&ready, port);
            }
            Answer::Reply(id, result) => {
                if let Some(tx) = locked(&pending).remove(&id) {
                    deliver(&tx, result);
                }
            }
            Answer::Ignore => {}
        }
    }
    fail_all(&pending, StreamError::Exited);
}

fn reaper(inner: Weak<Mutex<Inner>>, stop: Receiver<()>) {
    loop {
        match stop.recv_timeout(REAPER_PERIOD) {
            Err(RecvTimeoutError::Timeout) => {}
            _ => return,
        }
        let Some(inner) = inner.upgrade() else { return };
        let idle = {
            let mut guard = locked(&inner);
            let due = guard.running.is_some()
                && guard.leases.is_empty()
                && guard.idle_since.elapsed() >= IDLE_STOP;
            if due {
                guard.running.take()
            } else {
                None
            }
        };
        if let Some(r) = idle {
            r.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // rk-test: pure
    #[test]
    fn answers_are_parsed() {
        assert_eq!(
            parse_answer(r#"{"ready":true,"port":4123}"#),
            Answer::Ready(4123)
        );
        assert_eq!(parse_answer(r#"{"ready":true,"port":0}"#), Answer::Ignore);
        assert_eq!(
            parse_answer(r#"{"ready":true,"port":70000}"#),
            Answer::Ignore
        );
        assert_eq!(
            parse_answer(r#"{"id":3,"ok":{"lease":"x"}}"#),
            Answer::Reply(3, Ok(json!({"lease":"x"})))
        );
        assert_eq!(
            parse_answer(r#"{"id":4,"error":{"code":"open_failed","message":"no"}}"#),
            Answer::Reply(
                4,
                Err(StreamError::Failed {
                    code: "open_failed".into(),
                    message: "no".into()
                })
            )
        );
        assert_eq!(parse_answer("garbage"), Answer::Ignore);
    }

    // rk-test: pure
    #[test]
    fn nothing_starts_until_a_lease_and_bad_hashes_never_start_it() {
        let dir = std::env::temp_dir().join("rk-stream-test-none");
        let server = StreamServer::new(PathBuf::from("/nonexistent/stream-server"), dir, 1 << 30);
        assert!(!server.is_running());
        assert!(matches!(
            server.lease("abc", None, &[]),
            Err(StreamError::Invalid(_))
        ));
        assert!(!server.is_running());
        assert!(matches!(
            server.lease(&"a".repeat(40), None, &[]),
            Err(StreamError::Launch(_))
        ));
    }

    // rk-test: pure
    #[test]
    fn lease_debug_hides_the_capability() {
        let lease = Lease {
            url: "http://127.0.0.1:1/s/secret".into(),
            id: "secret".into(),
            file_name: "a.mkv".into(),
            length: 1,
        };
        assert!(!format!("{lease:?}").contains("secret"));
    }
}
