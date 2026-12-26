//! Loopback stream server sidecar entrypoint: delegates all protocol, lease, disk-space and HTTP
//! streaming logic to `rightkit-stream-server` (`server` feature) with Stream's chosen limits.

use std::process::ExitCode;
use std::time::Duration;

use rightkit_stream_server::server::{self, ServerLimits};

const LIMITS: ServerLimits = ServerLimits {
    keep_free_bytes: 2 * 1024 * 1024 * 1024,
    max_connections: 16,
    max_head_bytes: 16 * 1024,
    head_timeout: Duration::from_secs(10),
    max_trackers: 64,
    open_timeout: Duration::from_secs(180),
};

fn main() -> ExitCode {
    server::main(env!("CARGO_PKG_VERSION"), LIMITS)
}
