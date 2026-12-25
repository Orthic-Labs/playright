//! Shell <-> engine wire contract. The envelope (`hello`, `request`, `event`, `response`, and errors
//! that carry `retryable`) and the built-in `ping`/`doctor`/`shutdown` methods are rightkit-job-queue's
//! serve contract. This crate names the app's own methods and job kinds on top of it, and the one
//! private data root that the shell and the engine both resolve.
use std::path::PathBuf;

use rightkit_roots::mode::{self, AppId, Mode};

pub use rightkit_job_queue::{JobError, JobResult};

/// Engine name in the `hello` frame and in `doctor`.
pub const ENGINE_NAME: &str = "playright-engine";
/// Synchronous domain command: served by the CLI and the sidecar alike.
pub const METHOD_ECHO: &str = "echo";
/// Job kind for domain work submitted through `job.submit`. `echo` is the template's only kind.
pub const JOB_KIND_ECHO: &str = "echo";

/// Engine commands (docs/IMPLEMENTATION-CONTRACT.md). Served to the window through `engine_call` and as the CLI.
pub mod methods {
    pub const ADDONS_LIST: &str = "addons.list";
    pub const ADDONS_INSTALL: &str = "addons.install";
    pub const ADDONS_REMOVE: &str = "addons.remove";
    pub const CATALOGS_HOME: &str = "catalogs.home";
    pub const CATALOGS_PAGE: &str = "catalogs.page";
    pub const CATALOGS_EPISODES: &str = "catalogs.episodes";
    pub const META_GET: &str = "meta.get";
    pub const META_NEXT: &str = "meta.next";
    pub const STREAMS_LIST: &str = "streams.list";
    pub const STREAMS_RESOLVE: &str = "streams.resolve";
    pub const STREAMS_PLAYED: &str = "streams.played";
    pub const ACCOUNT_STATUS: &str = "account.status";
    pub const ACCOUNT_LOGIN: &str = "account.login";
    pub const ACCOUNT_LOGOUT: &str = "account.logout";
    pub const LIBRARY_LIST: &str = "library.list";
    pub const PROGRESS_SAVE: &str = "progress.save";
    pub const PROGRESS_LIST: &str = "progress.list";
    pub const PROGRESS_RESUME: &str = "progress.resume";
    pub const WATCHED_SET: &str = "watched.set";
    pub const WATCHED_LIST: &str = "watched.list";
    pub const HISTORY_RECORD: &str = "history.record";
    pub const HISTORY_LIST: &str = "history.list";
    pub const WATCHLIST_ADD: &str = "watchlist.add";
    pub const WATCHLIST_REMOVE: &str = "watchlist.remove";
    pub const WATCHLIST_LIST: &str = "watchlist.list";
    pub const SEARCH_UNIFIED: &str = "search.unified";
    pub const TMDB_STATUS: &str = "tmdb.status";
    pub const TMDB_SET: &str = "tmdb.set";
}

/// The OS credential-store namespace: the bundle identifier (`tauri.conf.json` `identifier`). Frozen per app.
pub const CREDENTIAL_NAMESPACE: &str = "com.orthiclabs.playright";
/// This app's identity for `rightkit_roots::mode`: the binding key and the folder name under the suite.
pub const APP: AppId = AppId::new("playright");

/// The release-or-test decision, made once per process. Every binary of the app reaches it before it opens a
/// store, a log or a credential (`app_data_root` calls it). Every build decides "release": the real
/// per-user roots, with no override read from the environment (QA runs on the real data under rightkit-qa's snapshot and restore).
pub fn init() -> &'static Mode {
    mode::init_or_exit(&APP)
}

/// This app's private data root: `<app folder>/data`, owner-only. In a release run the app folder is the per-user
/// suite location; in a QA run it is the isolated directory rightkit-qa created. Nothing else can move it.
pub fn app_data_root() -> Result<PathBuf, String> {
    let roots = mode::roots(&APP, init()).map_err(|e| e.to_string())?;
    let dir = roots.app_dir.join("data");
    rightkit_fs::ensure_private_dir(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
