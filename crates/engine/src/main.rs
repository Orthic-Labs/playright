//! playright-engine: the engine sidecar AND the headless CLI, one command table served by rightkit-job-queue.
//!
//!   playright-engine [--stdio]                    serve rightkit-job-queue frames over stdio (the shell supervises it)
//!   playright-engine <words> [--input <json>]     one-shot CLI (rightkit-job-queue `run_cli`); JSON on stdout
//!   playright-engine contract [--json]            the app's CLI contract (M22): every tool with its effect and approval
//!
//! Failure: `{"error":{"code","message"}}` on stdout. Exit codes: 0 ok, 1 state not reached, 2 refused or bad
//! usage (an unknown command included), 3 no result known. Domain work is job kinds (`job.submit`); `echo` is
//! also a synchronous command.
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use playright_protocol::{
    app_data_root, methods as m, JobError, JobResult, CREDENTIAL_NAMESPACE, ENGINE_NAME,
    JOB_KIND_ECHO, METHOD_ECHO,
};
use rightkit_crash::{install_process_hook, CrashConfig, ProcessKind};
use rightkit_job_queue::{
    run_cli, serve, CommandSet, Dispatcher, Job, JobCommands, JobControl, JobHandler, JobLocks,
    JobStore, Runner, Sink, CONTRACT_VERSION,
};
mod stremio;
mod stremio_env;

use rightkit_media_library::{Config as LibraryConfig, Library, LibraryError, Limits};
use serde_json::{json, Value};
use stremio::{Stremio, StremioConfig, StremioError};

const USAGE: &str = "usage: playright-engine [--stdio] | contract [--json] | doctor | <command words> [--input <json>] | job submit --input <json> [--wait] | --version\n  e.g. playright-engine catalogs home; playright-engine search unified --input '{\"query\":\"dune\",\"requestId\":\"1\"}'";

/// The tools this engine offers through its CLI, with the consequence class of each (SHAPE §4): name, summary, effect, approval.
const TOOLS: &[(&str, &str, &str, &str)] = &[
    (
        "echo",
        "Return the input unchanged (a synchronous command).",
        "read",
        "none",
    ),
    (
        "job submit",
        "Queue a durable echo job; `--wait` returns its result.",
        "write",
        "none",
    ),
    (
        "addons list",
        "List installed Stremio add-ons (Cinemeta by default).",
        "read",
        "none",
    ),
    (
        "addons install",
        "Install a Stremio add-on from its https manifest URL.",
        "write",
        "user",
    ),
    (
        "addons remove",
        "Remove an installed add-on.",
        "write",
        "user",
    ),
    (
        "catalogs home",
        "First page of every catalogue that needs no extra, one row per catalogue.",
        "read",
        "none",
    ),
    (
        "catalogs page",
        "One page of one catalogue (skip, genre).",
        "read",
        "none",
    ),
    (
        "catalogs episodes",
        "Recent and scheduled episodes of the given series, from the add-ons that keep a release calendar.",
        "read",
        "none",
    ),
    (
        "meta get",
        "Details and episodes for one title.",
        "read",
        "none",
    ),
    (
        "meta next",
        "The episode after one video of a title, by stremio-core's next-video rule.",
        "read",
        "none",
    ),
    (
        "streams list",
        "Stream candidates for a title or episode, as opaque ids.",
        "read",
        "none",
    ),
    (
        "streams resolve",
        "What a stream candidate plays: a direct link, a torrent or an external page.",
        "read",
        "none",
    ),
    (
        "streams played",
        "Remember the stream a video was played with, so its next list (and the next episode) offers it first.",
        "write",
        "none",
    ),
    (
        "account status",
        "Whether a Stremio account is signed in.",
        "read",
        "none",
    ),
    (
        "account login",
        "Sign in to a Stremio account (email and password; the password is not stored).",
        "write",
        "user",
    ),
    (
        "account logout",
        "Sign out of the Stremio account.",
        "write",
        "user",
    ),
    (
        "library list",
        "The signed-in account's Stremio library.",
        "read",
        "none",
    ),
    (
        "progress save",
        "Record a native playback position.",
        "write",
        "none",
    ),
    (
        "progress list",
        "Continue watching: unfinished native playback, newest first.",
        "read",
        "none",
    ),
    (
        "progress resume",
        "Where to resume one title or episode.",
        "read",
        "none",
    ),
    (
        "watched set",
        "Mark films or episodes as watched or not watched.",
        "write",
        "none",
    ),
    (
        "watched list",
        "What was watched, newest first; for one title when its id is given.",
        "read",
        "none",
    ),
    (
        "history record",
        "Record that a service page was opened (stripped https URL).",
        "write",
        "none",
    ),
    (
        "history list",
        "Recently opened service pages.",
        "read",
        "none",
    ),
    (
        "watchlist add",
        "Add a title to the watchlist.",
        "write",
        "none",
    ),
    (
        "watchlist remove",
        "Remove a title from the watchlist.",
        "write",
        "none",
    ),
    (
        "watchlist list",
        "The watchlist, newest first.",
        "read",
        "none",
    ),
    (
        "search unified",
        "Search every add-on catalogue, merged by id, with TMDB providers when a key is set.",
        "read",
        "none",
    ),
    ("tmdb status", "Whether a TMDB key is set.", "read", "none"),
    (
        "tmdb set",
        "Set or clear the TMDB key (kept in the OS credential store).",
        "write",
        "user",
    ),
];

/// The app's CLI contract (M22, schema rightkit-agent-tools/app-contract/1, contract version 2). Built here until
/// rightkit-agent-tools 0.4.0 ships `host::run`, which replaces this local builder.
fn contract() -> Value {
    json!({
        "contract": format!("{ENGINE_NAME}-cli"),
        "contract_version": 2,
        "schema": "rightkit-agent-tools/app-contract/1",
        "app": ENGINE_NAME,
        "app_version": env!("CARGO_PKG_VERSION"),
        "platforms": ["macos", "windows"],
        "exit_codes": { "0": "ok", "1": "state not reached", "2": "refused or bad usage", "3": "no result known" },
        "tools": TOOLS.iter().map(|(name, summary, effect, approval)| json!({
            "name": name, "summary": summary, "effect": effect, "approval": approval, "availability": "engine",
        })).collect::<Vec<_>>(),
    })
}

/// Runs one job of a known kind. Each kind is one domain command, expressed as durable work.
struct DomainJobs;

impl JobHandler for DomainJobs {
    fn run(&self, job: &Job, _ctl: &JobControl) -> JobResult<Value> {
        match job.kind.as_str() {
            JOB_KIND_ECHO => Ok(job.request.clone()),
            other => Err(JobError::new(
                "unknown_kind",
                format!("unknown job kind: {other}"),
            )),
        }
    }
}

/// Synchronous domain commands: the Stremio engine and the hub domain (rightkit-media-library).
struct DomainCommands {
    stremio: Stremio,
    library: Library,
}

const WRITE_METHODS: &[&str] = &[
    m::ADDONS_INSTALL,
    m::ADDONS_REMOVE,
    m::ACCOUNT_LOGIN,
    m::ACCOUNT_LOGOUT,
    m::STREAMS_PLAYED,
    m::PROGRESS_SAVE,
    m::WATCHED_SET,
    m::HISTORY_RECORD,
    m::WATCHLIST_ADD,
    m::WATCHLIST_REMOVE,
    m::TMDB_SET,
];

fn from_stremio(e: StremioError) -> JobError {
    JobError::new(e.code, e.message)
}

fn from_library(e: LibraryError) -> JobError {
    JobError::new(e.code, e.message)
}

fn text<'a>(params: &'a Value, key: &str) -> JobResult<&'a str> {
    params
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| JobError::new("invalid_input", format!("{key} is required")))
}

fn opt_text<'a>(params: &'a Value, key: &str) -> Option<&'a str> {
    params
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

impl CommandSet for DomainCommands {
    fn methods(&self) -> Vec<String> {
        [
            METHOD_ECHO,
            m::ADDONS_LIST,
            m::ADDONS_INSTALL,
            m::ADDONS_REMOVE,
            m::CATALOGS_HOME,
            m::CATALOGS_PAGE,
            m::CATALOGS_EPISODES,
            m::META_GET,
            m::META_NEXT,
            m::STREAMS_LIST,
            m::STREAMS_RESOLVE,
            m::STREAMS_PLAYED,
            m::ACCOUNT_STATUS,
            m::ACCOUNT_LOGIN,
            m::ACCOUNT_LOGOUT,
            m::LIBRARY_LIST,
            m::PROGRESS_SAVE,
            m::PROGRESS_LIST,
            m::PROGRESS_RESUME,
            m::WATCHED_SET,
            m::WATCHED_LIST,
            m::HISTORY_RECORD,
            m::HISTORY_LIST,
            m::WATCHLIST_ADD,
            m::WATCHLIST_REMOVE,
            m::WATCHLIST_LIST,
            m::SEARCH_UNIFIED,
            m::TMDB_STATUS,
            m::TMDB_SET,
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
    }

    fn call(&self, method: &str, params: &Value, dry_run: bool, _emit: &Sink) -> JobResult<Value> {
        if dry_run && WRITE_METHODS.contains(&method) {
            return Ok(json!({ "dryRun": true, "method": method }));
        }
        let s = &self.stremio;
        let lib = &self.library;
        match method {
            METHOD_ECHO => Ok(params.clone()),
            m::ADDONS_LIST => s.list_addons().map_err(from_stremio),
            m::ADDONS_INSTALL => s
                .install_addon(text(params, "transportUrl")?)
                .map_err(from_stremio),
            m::ADDONS_REMOVE => s
                .remove_addon(text(params, "transportUrl")?)
                .map(|_| json!({}))
                .map_err(from_stremio),
            m::CATALOGS_HOME => s.home().map_err(from_stremio),
            m::CATALOGS_PAGE => s
                .catalog_page(
                    text(params, "transportUrl")?,
                    text(params, "type")?,
                    text(params, "id")?,
                    params.get("skip").and_then(Value::as_u64),
                    opt_text(params, "genre"),
                )
                .map_err(from_stremio),
            m::CATALOGS_EPISODES => {
                let ids: Vec<String> = params
                    .get("ids")
                    .and_then(Value::as_array)
                    .map(|ids| {
                        ids.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                s.episodes(&ids).map_err(from_stremio)
            }
            m::META_GET => s
                .meta(text(params, "type")?, text(params, "id")?)
                .map_err(from_stremio),
            m::META_NEXT => s
                .next_video(
                    text(params, "type")?,
                    text(params, "id")?,
                    text(params, "videoId")?,
                )
                .map_err(from_stremio),
            m::STREAMS_LIST => s
                .streams(
                    text(params, "type")?,
                    text(params, "id")?,
                    opt_text(params, "metaId"),
                )
                .map_err(from_stremio),
            m::STREAMS_PLAYED => {
                let meta_id = text(params, "metaId")?;
                s.record_stream(
                    text(params, "candidateId")?,
                    text(params, "type")?,
                    meta_id,
                    opt_text(params, "videoId").unwrap_or(meta_id),
                )
                .map(|()| json!({}))
                .map_err(from_stremio)
            }
            m::STREAMS_RESOLVE => s
                .resolve(text(params, "candidateId")?)
                .map_err(from_stremio),
            m::ACCOUNT_STATUS => Ok(s.account_status()),
            m::ACCOUNT_LOGIN => s
                .login(text(params, "email")?, text(params, "password")?)
                .map_err(from_stremio),
            m::ACCOUNT_LOGOUT => s.logout().map_err(from_stremio),
            m::LIBRARY_LIST => s.library().map_err(from_stremio),
            m::PROGRESS_SAVE => lib
                .save_progress(params)
                .map(|_| json!({}))
                .map_err(from_library),
            m::PROGRESS_LIST => lib.progress().map_err(from_library),
            m::WATCHED_SET => lib
                .set_watched(params)
                .map(|()| json!({}))
                .map_err(from_library),
            m::WATCHED_LIST => lib
                .watched(opt_text(params, "mediaId"))
                .map_err(from_library),
            m::PROGRESS_RESUME => lib
                .resume_position(text(params, "mediaId")?, opt_text(params, "videoId"))
                .map(|pos| json!({ "positionSec": pos }))
                .map_err(from_library),
            m::HISTORY_RECORD => lib
                .record_history(params)
                .map(|_| json!({}))
                .map_err(from_library),
            m::HISTORY_LIST => lib
                .history(params.get("limit").and_then(Value::as_u64))
                .map_err(from_library),
            m::WATCHLIST_ADD => lib
                .watchlist_add(params)
                .map(|_| json!({}))
                .map_err(from_library),
            m::WATCHLIST_REMOVE => lib
                .watchlist_remove(text(params, "id")?)
                .map(|_| json!({}))
                .map_err(from_library),
            m::WATCHLIST_LIST => lib.watchlist().map_err(from_library),
            m::SEARCH_UNIFIED => {
                let request_id = params.get("requestId").cloned().unwrap_or(Value::Null);
                let results = s.search(text(params, "query")?).map_err(from_stremio)?;
                let mut out = lib.unified(results, opt_text(params, "region"));
                out["requestId"] = request_id;
                Ok(out)
            }
            m::TMDB_STATUS => Ok(lib.tmdb_status()),
            m::TMDB_SET => lib
                .tmdb_set(params.get("key").and_then(Value::as_str))
                .map_err(from_library),
            other => Err(JobError::new(
                "unknown_method",
                format!("unknown method: {other}"),
            )),
        }
    }
}

/// The engine's own user agent for add-on, Stremio API and TMDB requests.
fn user_agent() -> String {
    format!("{ENGINE_NAME}/{}", env!("CARGO_PKG_VERSION"))
}

/// The hub library's bounds. The account names the TMDB key people have already saved: it never changes.
fn library_config() -> LibraryConfig {
    LibraryConfig {
        tmdb_account: "tmdb-api-key".to_owned(),
        user_agent: user_agent(),
        limits: Limits {
            history_cap: 500,
            history_page: 30,
            progress_scan: 200,
            watched_page: 5000,
            // Every episode of a long-running series in one go.
            marked_videos: 5000,
            min_resume_sec: 30.0,
            finished: 0.95,
            provider_lookups: 8,
            tmdb_timeout: Duration::from_secs(15),
            tmdb_response_bytes: 2 * 1024 * 1024,
            tmdb_key_bytes: 1024,
            service_id_chars: 64,
            url_chars: 2048,
            title_chars: 300,
            watchlist_id_chars: 200,
            media_id_chars: 300,
            type_chars: 32,
            name_chars: 300,
        },
    }
}

/// The Stremio engine and the hub library, under the app data root. Opening touches no network.
fn domain(data: &Path) -> Result<DomainCommands, String> {
    // The TMDB key and the Stremio account's key live in the OS credential store (M11). Without a usable store TMDB is
    // unavailable and a Stremio sign-in lasts only this run.
    let credentials = || {
        rightkit_credentials::Namespace::new(CREDENTIAL_NAMESPACE)
            .ok()
            .map(|ns| rightkit_credentials::Store::open(rightkit_credentials::Config::new(ns)))
    };
    let stremio = Stremio::open(StremioConfig {
        data_dir: data.join("stremio"),
        user_agent: user_agent(),
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        credentials: credentials(),
    })
    .map_err(|e| e.to_string())?;
    let library = Library::open(&data.join("library.db"), credentials(), library_config())
        .map_err(|e| e.to_string())?;
    Ok(DomainCommands { stremio, library })
}

/// The one dispatcher behind both surfaces. The durable job store lives under the app data root.
fn dispatcher(data: &Path) -> Result<Dispatcher, String> {
    let dir = data.join("engine");
    let locks = dir.join("locks");
    std::fs::create_dir_all(&locks).map_err(|e| format!("create {}: {e}", locks.display()))?;
    let store = JobStore::open(dir.join("jobs.sqlite")).map_err(|e| e.to_string())?;
    let runner = Runner::new(Arc::new(store), JobLocks::new(&locks), Arc::new(DomainJobs));
    let root = data.display().to_string();
    Ok(Dispatcher::new(ENGINE_NAME, env!("CARGO_PKG_VERSION"))
        .with_doctor(Arc::new(move |dry_run: bool, methods: &[String]| {
            json!({
                "ok": true,
                "engine": ENGINE_NAME,
                "version": env!("CARGO_PKG_VERSION"),
                "contract_version": CONTRACT_VERSION,
                "app_data": root,
                "dry_run": dry_run,
                "methods": methods,
            })
        }))
        .with(Arc::new(domain(data)?))
        .with(Arc::new(JobCommands::new(Arc::new(runner)))))
}

fn exit_with(code: &str, message: &str, exit: i32) -> ! {
    println!(
        "{}",
        json!({ "error": { "code": code, "message": message } })
    );
    std::process::exit(exit)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") | Some("-V") => {
            println!("{}", json!({ "version": env!("CARGO_PKG_VERSION") }));
            return;
        }
        Some("--help") | Some("-h") | Some("help") => {
            eprintln!("{USAGE}");
            return;
        }
        // The contract needs no data root and opens no store: an agent may read it before the app ever ran.
        Some("contract") => {
            println!("{}", contract());
            return;
        }
        _ => {}
    }
    // `app_data_root` makes the process-wide release-or-test decision first (rightkit_daemon::mode), before any store opens.
    let data = app_data_root().unwrap_or_else(|e| exit_with("data_root", &e, 1));
    install_process_hook(
        ProcessKind::Engine,
        CrashConfig::new(ENGINE_NAME, env!("CARGO_PKG_VERSION"), data.join("crashes")),
    );
    let dispatcher = dispatcher(&data).unwrap_or_else(|e| exit_with("engine_start", &e, 1));

    if args.is_empty() || args[0] == "--stdio" {
        let served = serve(
            Arc::new(dispatcher),
            io::BufReader::new(io::stdin()),
            io::stdout(),
            false,
        );
        std::process::exit(if served.is_ok() { 0 } else { 1 });
    }

    let mut out: Vec<u8> = Vec::new();
    let code = run_cli(
        &dispatcher,
        args.into_iter(),
        &mut io::stdin(),
        &mut out,
        &mut io::stderr(),
    );
    // An unknown command is a refusal (exit 2, code `unknown_command`), as rightkit-job-queue reports it: exit 3 means no result known.
    // A closed stdout cannot carry the answer; the exit code still reports the outcome, and the reason goes to stderr.
    if let Err(e) = io::stdout().write_all(&out) {
        eprintln!("playright-engine: could not write the result to stdout: {e}");
    }
    std::process::exit(code);
}
