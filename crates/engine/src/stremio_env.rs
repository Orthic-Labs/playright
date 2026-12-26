//! The `Env` stremio-core runs on, over RightKit's bounded public-web requests and private storage (`rightkit-stremio`),
//! with no analytics. stremio-core's `Env` is static, so the state lives in a process-wide cell set once by [`init`].

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use chrono::{DateTime, Utc};
use futures::future;
use http::Request;
use rightkit_stremio::{HostError, Storage, Web, WebLimits};
use serde::{Deserialize, Serialize};
use stremio_core::models::ctx::Ctx;
use stremio_core::models::streaming_server::StreamingServer;
use stremio_core::runtime::{
    ConditionalSend, Env, EnvError, EnvFuture, EnvFutureExt, TryEnvFuture,
};
use stremio_core::types::remote_config::ClientInfo;

struct EnvState {
    web: Web,
    storage: Storage,
    app_version: String,
}

static STATE: OnceLock<EnvState> = OnceLock::new();

fn env_error(e: HostError) -> EnvError {
    match e {
        HostError::Fetch(m) => EnvError::Fetch(m),
        HostError::Serde(m) => EnvError::Serde(m),
        HostError::Read(m) => EnvError::StorageReadError(m),
        HostError::Write(m) => EnvError::StorageWriteError(m),
    }
}

/// Set the process-wide environment once. A second call keeps the first configuration.
pub fn init(dir: PathBuf, user_agent: &str, app_version: &str) -> Result<(), EnvError> {
    let storage = Storage::open(dir).map_err(env_error)?;
    STATE.get_or_init(|| EnvState {
        web: Web::new(
            user_agent,
            WebLimits {
                max_body_bytes: 8 * 1024 * 1024,
                max_redirects: 5,
                request_timeout: Duration::from_secs(30),
            },
        ),
        storage,
        app_version: app_version.to_owned(),
    });
    Ok(())
}

fn state() -> Result<&'static EnvState, EnvError> {
    STATE.get().ok_or(EnvError::StorageUnavailable)
}

pub fn web() -> Result<&'static Web, EnvError> {
    state().map(|s| &s.web)
}

pub fn storage() -> Result<&'static Storage, EnvError> {
    state().map(|s| &s.storage)
}

/// The environment type handed to stremio-core.
pub enum DesktopEnv {}

impl Env for DesktopEnv {
    fn fetch<
        IN: Serialize + ConditionalSend + 'static,
        OUT: for<'de> Deserialize<'de> + ConditionalSend + 'static,
    >(
        request: Request<IN>,
    ) -> TryEnvFuture<OUT> {
        // Runs when polled; the engine polls on its own worker threads, never on a UI thread.
        future::lazy(move |_| web()?.fetch(request).map_err(env_error)).boxed_env()
    }

    fn get_storage<T: for<'de> Deserialize<'de> + ConditionalSend + 'static>(
        key: &str,
    ) -> TryEnvFuture<Option<T>> {
        future::ready(storage().and_then(|s| s.get(key).map_err(env_error))).boxed_env()
    }

    fn set_storage<T: Serialize>(key: &str, value: Option<&T>) -> TryEnvFuture<()> {
        future::ready(storage().and_then(|s| s.set(key, value).map_err(env_error))).boxed_env()
    }

    fn exec_concurrent<F: std::future::Future<Output = ()> + ConditionalSend + 'static>(future: F) {
        futures::executor::block_on(future);
    }

    fn exec_sequential<F: std::future::Future<Output = ()> + ConditionalSend + 'static>(future: F) {
        futures::executor::block_on(future);
    }

    fn now() -> DateTime<Utc> {
        Utc::now()
    }

    fn flush_analytics() -> EnvFuture<'static, ()> {
        future::ready(()).boxed_env()
    }

    fn client_info() -> ClientInfo {
        ClientInfo {
            platform: std::env::consts::OS.to_owned(),
            os: Some(std::env::consts::OS.to_owned()),
            app_version: STATE.get().map(|s| s.app_version.clone()),
            shell_version: None,
            installation_id: None,
            notification_templates: Vec::new(),
        }
    }

    fn analytics_context(
        _ctx: &Ctx,
        _streaming_server: &StreamingServer,
        _path: &str,
    ) -> serde_json::Value {
        serde_json::Value::Null
    }

    // stremio-core declares `log` only under debug_assertions. rustdoc sets that cfg for this crate even in a release
    // documentation build, where the dependency was compiled without it, so the method is left out of doc builds.
    #[cfg(all(debug_assertions, not(doc)))]
    fn log(message: String) {
        eprintln!("[stremio-core] {message}");
    }
}
