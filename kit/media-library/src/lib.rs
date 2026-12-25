//! Media hub domain for RightKit apps, on `rightkit-db`.
//!
//! - **Opened-history**: which service pages were open (URL sampled at hide and close, already stripped by the caller
//!   to the registry's safe form). Recorded as "opened", never as "watched"; the page is never read.
//! - **Watchlist**: a local list keyed by the catalogue id (IMDb or TMDB).
//! - **Progress**: native playback positions, written at pause, seek, stop and on a timer by the caller; the source of
//!   "continue watching".
//! - **Unified search**: merges catalogue results by id only, and adds TMDB watch providers for a region when the
//!   user has set a TMDB key. Availability is indicative, never proof of entitlement.
//!
//! The crate stores no product name. The app passes its database path, its credential store and a user agent.

use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rightkit_db::rusqlite::{params, Connection, OptionalExtension};
use rightkit_db::{migrate, DbOptions, MigrateOptions, Migration, Step};
use serde_json::{json, Map, Value};

/// History entries kept; older ones are pruned on write.
pub const HISTORY_CAP: i64 = 500;
/// Progress below this many seconds is not worth resuming; above `FINISHED` of the duration counts as finished.
pub const MIN_RESUME_SEC: f64 = 30.0;
pub const FINISHED: f64 = 0.95;
/// Titles whose providers are looked up per search.
pub const PROVIDER_LOOKUPS: usize = 8;

const TMDB_HOST: &str = "api.themoviedb.org";
const TMDB_ACCOUNT: &str = "tmdb-api-key";

#[derive(Debug, Clone)]
pub struct LibraryError {
    pub code: &'static str,
    pub message: String,
}

impl LibraryError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for LibraryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for LibraryError {}

fn db_err(e: impl std::fmt::Display) -> LibraryError {
    LibraryError::new("database", e.to_string())
}

pub type Result<T> = std::result::Result<T, LibraryError>;

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "history, watchlist, progress",
        up: Step::Sql(
            "CREATE TABLE history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            service_id TEXT NOT NULL,
            url TEXT NOT NULL,
            title TEXT,
            opened_at INTEGER NOT NULL
        );
        CREATE INDEX history_opened ON history(opened_at DESC);
        CREATE TABLE watchlist (
            id TEXT PRIMARY KEY,
            type TEXT NOT NULL,
            name TEXT NOT NULL,
            poster TEXT,
            added_at INTEGER NOT NULL
        );
        CREATE TABLE progress (
            media_id TEXT NOT NULL,
            video_id TEXT NOT NULL DEFAULT '',
            type TEXT NOT NULL,
            name TEXT NOT NULL,
            poster TEXT,
            position_sec REAL NOT NULL,
            duration_sec REAL NOT NULL,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY (media_id, video_id)
        );
        CREATE INDEX progress_updated ON progress(updated_at DESC);",
        ),
        down: Some("DROP TABLE progress; DROP TABLE watchlist; DROP TABLE history;"),
    },
    Migration {
        version: 2,
        name: "watched",
        // What was already played to its end counts as watched.
        up: Step::Sql(
            "CREATE TABLE watched (
            media_id TEXT NOT NULL,
            video_id TEXT NOT NULL DEFAULT '',
            type TEXT NOT NULL,
            name TEXT NOT NULL,
            poster TEXT,
            plays INTEGER NOT NULL DEFAULT 1,
            watched_at INTEGER NOT NULL,
            PRIMARY KEY (media_id, video_id)
        );
        CREATE INDEX watched_at_idx ON watched(watched_at DESC);
        INSERT INTO watched (media_id, video_id, type, name, poster, watched_at)
            SELECT media_id, video_id, type, name, poster, updated_at FROM progress
            WHERE duration_sec > 0 AND position_sec >= duration_sec * 0.95;",
        ),
        down: Some("DROP TABLE watched;"),
    },
];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn opt_text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .filter(|s| !s.is_empty())
}

fn req_text(value: &Value, key: &str, max: usize) -> Result<String> {
    let text = opt_text(value, key)
        .ok_or_else(|| LibraryError::new("invalid_input", format!("{key} is required")))?;
    if text.chars().count() > max {
        return Err(LibraryError::new(
            "invalid_input",
            format!("{key} is too long"),
        ));
    }
    Ok(text)
}

/// Only https artwork is kept.
fn poster(value: &Value) -> Option<String> {
    opt_text(value, "poster").filter(|p| url::Url::parse(p).is_ok_and(|u| u.scheme() == "https"))
}

pub struct Library {
    conn: Mutex<Connection>,
    credentials: Option<rightkit_credentials::Store>,
    tmdb_http: rightkit_http::Client,
}

impl Library {
    /// Open (and migrate) the database at `path`. `credentials` holds the TMDB key; `None` disables TMDB.
    pub fn open(
        path: &Path,
        credentials: Option<rightkit_credentials::Store>,
        user_agent: &str,
    ) -> Result<Self> {
        let options = DbOptions::new(path);
        let conn = options.open_writer().map_err(db_err)?;
        migrate(&conn, Some(path), MIGRATIONS, &MigrateOptions::default()).map_err(db_err)?;
        Ok(Self::with_connection(conn, credentials, user_agent))
    }

    fn with_connection(
        conn: Connection,
        credentials: Option<rightkit_credentials::Store>,
        user_agent: &str,
    ) -> Self {
        let mut config = rightkit_http::ClientConfig::first_party(vec![TMDB_HOST.to_owned()]);
        config.user_agent = user_agent.to_owned();
        config.max_response_bytes = 2 * 1024 * 1024;
        config.request_timeout = std::time::Duration::from_secs(15);
        Library {
            conn: Mutex::new(conn),
            credentials,
            tmdb_http: rightkit_http::Client::new(config),
        }
    }

    // ---- history ---------------------------------------------------------------------------------------------

    /// `{ serviceId, url, title? }`. The URL must already be the registry's stripped form; non-https is refused.
    pub fn record_history(&self, input: &Value) -> Result<()> {
        let service_id = req_text(input, "serviceId", 64)?;
        let url = req_text(input, "url", 2048)?;
        let parsed = url::Url::parse(&url)
            .map_err(|_| LibraryError::new("invalid_input", "url is not a URL"))?;
        if parsed.scheme() != "https"
            || parsed.fragment().is_some()
            || !parsed.username().is_empty()
        {
            return Err(LibraryError::new(
                "invalid_input",
                "only stripped https URLs are recorded",
            ));
        }
        let title = opt_text(input, "title").map(|t| t.chars().take(300).collect::<String>());
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        // Re-opening the same page moves it to the top instead of adding a duplicate.
        conn.execute(
            "DELETE FROM history WHERE service_id = ?1 AND url = ?2",
            params![service_id, url],
        )
        .map_err(db_err)?;
        conn.execute(
            "INSERT INTO history (service_id, url, title, opened_at) VALUES (?1, ?2, ?3, ?4)",
            params![service_id, url, title, now_ms()],
        )
        .map_err(db_err)?;
        conn.execute(
            "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY opened_at DESC, id DESC LIMIT ?1)",
            params![HISTORY_CAP],
        )
        .map_err(db_err)?;
        Ok(())
    }

    /// `{ items: [{ serviceId, url, title?, openedAt }] }`, newest first.
    pub fn history(&self, limit: Option<u64>) -> Result<Value> {
        let limit = limit.unwrap_or(30).clamp(1, HISTORY_CAP as u64) as i64;
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        let mut stmt = conn
            .prepare("SELECT service_id, url, title, opened_at FROM history ORDER BY opened_at DESC, id DESC LIMIT ?1")
            .map_err(db_err)?;
        let items = stmt
            .query_map(params![limit], |r| {
                Ok(json!({
                    "serviceId": r.get::<_, String>(0)?,
                    "url": r.get::<_, String>(1)?,
                    "title": r.get::<_, Option<String>>(2)?,
                    "openedAt": r.get::<_, i64>(3)?,
                }))
            })
            .map_err(db_err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(json!({ "items": items }))
    }

    // ---- watchlist -------------------------------------------------------------------------------------------

    /// `{ id, type, name, poster? }`
    pub fn watchlist_add(&self, input: &Value) -> Result<()> {
        let id = req_text(input, "id", 200)?;
        let kind = req_text(input, "type", 32)?;
        let name = req_text(input, "name", 300)?;
        self.conn
            .lock().unwrap_or_else(|p| p.into_inner())
            .execute(
                "INSERT INTO watchlist (id, type, name, poster, added_at) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET type = excluded.type, name = excluded.name, poster = excluded.poster",
                params![id, kind, name, poster(input), now_ms()],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn watchlist_remove(&self, id: &str) -> Result<()> {
        self.conn
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .execute("DELETE FROM watchlist WHERE id = ?1", params![id])
            .map_err(db_err)?;
        Ok(())
    }

    /// `{ items: [{ id, type, name, poster?, addedAt }] }`, newest first.
    pub fn watchlist(&self) -> Result<Value> {
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        let mut stmt = conn
            .prepare(
                "SELECT id, type, name, poster, added_at FROM watchlist ORDER BY added_at DESC",
            )
            .map_err(db_err)?;
        let items = stmt
            .query_map([], |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "type": r.get::<_, String>(1)?,
                    "name": r.get::<_, String>(2)?,
                    "poster": r.get::<_, Option<String>>(3)?,
                    "addedAt": r.get::<_, i64>(4)?,
                }))
            })
            .map_err(db_err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(json!({ "items": items }))
    }

    // ---- progress --------------------------------------------------------------------------------------------

    /// `{ mediaId, type, videoId?, name, poster?, positionSec, durationSec }`
    pub fn save_progress(&self, input: &Value) -> Result<()> {
        let media_id = req_text(input, "mediaId", 300)?;
        let kind = req_text(input, "type", 32)?;
        let name = req_text(input, "name", 300)?;
        let video_id = opt_text(input, "videoId").unwrap_or_default();
        let position = input
            .get("positionSec")
            .and_then(Value::as_f64)
            .unwrap_or(-1.0);
        let duration = input
            .get("durationSec")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        if !(position.is_finite() && duration.is_finite()) || position < 0.0 || duration < 0.0 {
            return Err(LibraryError::new(
                "invalid_input",
                "positionSec and durationSec must be non-negative",
            ));
        }
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        let before: Option<(f64, f64)> = conn
            .query_row(
                "SELECT position_sec, duration_sec FROM progress WHERE media_id = ?1 AND video_id = ?2",
                params![media_id, video_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        // Reaching the end counts once; the positions saved after it do not count again.
        if finished(position, duration) && !before.is_some_and(|(p, d)| finished(p, d)) {
            conn.execute(
                "INSERT INTO watched (media_id, video_id, type, name, poster, watched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(media_id, video_id) DO UPDATE SET plays = plays + 1, watched_at = excluded.watched_at",
                params![media_id, video_id, kind, name, poster(input), now_ms()],
            )
            .map_err(db_err)?;
        }
        conn.execute(
                "INSERT INTO progress (media_id, video_id, type, name, poster, position_sec, duration_sec, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(media_id, video_id) DO UPDATE SET type = excluded.type, name = excluded.name,
                   poster = COALESCE(excluded.poster, progress.poster), position_sec = excluded.position_sec,
                   duration_sec = excluded.duration_sec, updated_at = excluded.updated_at",
                params![media_id, video_id, kind, name, poster(input), position, duration, now_ms()],
            )
            .map_err(db_err)?;
        Ok(())
    }

    /// Where to resume `media_id`/`video_id`, if it is worth resuming.
    pub fn resume_position(&self, media_id: &str, video_id: Option<&str>) -> Result<Option<f64>> {
        let row: Option<(f64, f64)> = self
            .conn
            .lock().unwrap_or_else(|p| p.into_inner())
            .query_row(
                "SELECT position_sec, duration_sec FROM progress WHERE media_id = ?1 AND video_id = ?2",
                params![media_id, video_id.unwrap_or("")],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        Ok(row.and_then(|(pos, dur)| resumable(pos, dur).then_some(pos)))
    }

    /// `{ mediaId, type, name, poster?, videoIds?, watched }`. Without `videoIds` it is the title itself (a film).
    /// A saved position goes either way: a watched video has nothing to resume, and one that is not starts over.
    pub fn set_watched(&self, input: &Value) -> Result<()> {
        let media_id = req_text(input, "mediaId", 300)?;
        let kind = req_text(input, "type", 32)?;
        let name = req_text(input, "name", 300)?;
        let on = input
            .get("watched")
            .and_then(Value::as_bool)
            .ok_or_else(|| LibraryError::new("invalid_input", "watched must be true or false"))?;
        let videos: Vec<String> = match input.get("videoIds").and_then(Value::as_array) {
            Some(ids) => ids
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            None => vec![String::new()],
        };
        let mut conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        let tx = conn.transaction().map_err(db_err)?;
        for video in &videos {
            tx.execute(
                "DELETE FROM progress WHERE media_id = ?1 AND video_id = ?2",
                params![media_id, video],
            )
            .map_err(db_err)?;
            if on {
                tx.execute(
                    "INSERT INTO watched (media_id, video_id, type, name, poster, watched_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(media_id, video_id) DO NOTHING",
                    params![media_id, video, kind, name, poster(input), now_ms()],
                )
            } else {
                tx.execute(
                    "DELETE FROM watched WHERE media_id = ?1 AND video_id = ?2",
                    params![media_id, video],
                )
            }
            .map_err(db_err)?;
        }
        tx.commit().map_err(db_err)
    }

    /// `{ items: [{ mediaId, videoId?, type, name, poster?, plays, watchedAt }] }`, newest first.
    pub fn watched(&self, media_id: Option<&str>) -> Result<Value> {
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        let mut stmt = conn
            .prepare(
                "SELECT media_id, video_id, type, name, poster, plays, watched_at FROM watched
                 WHERE ?1 IS NULL OR media_id = ?1 ORDER BY watched_at DESC LIMIT 5000",
            )
            .map_err(db_err)?;
        let items = stmt
            .query_map(params![media_id], |r| {
                Ok(json!({
                    "mediaId": r.get::<_, String>(0)?,
                    "videoId": Some(r.get::<_, String>(1)?).filter(|v| !v.is_empty()),
                    "type": r.get::<_, String>(2)?,
                    "name": r.get::<_, String>(3)?,
                    "poster": r.get::<_, Option<String>>(4)?,
                    "plays": r.get::<_, i64>(5)?,
                    "watchedAt": r.get::<_, i64>(6)?,
                }))
            })
            .map_err(db_err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(json!({ "items": items }))
    }

    /// Continue watching: unfinished items, newest first, one per title.
    pub fn progress(&self) -> Result<Value> {
        let conn = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        let mut stmt = conn
            .prepare(
                "SELECT media_id, video_id, type, name, poster, position_sec, duration_sec, updated_at
                 FROM progress ORDER BY updated_at DESC LIMIT 200",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, f64>(5)?,
                    r.get::<_, f64>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            })
            .map_err(db_err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(db_err)?;
        let mut seen = std::collections::HashSet::new();
        let items: Vec<Value> = rows
            .into_iter()
            .filter(|(media_id, ..)| seen.insert(media_id.clone()))
            .filter(|(_, _, _, _, _, pos, dur, _)| resumable(*pos, *dur))
            .map(|(media_id, video_id, kind, name, poster, pos, dur, at)| {
                json!({
                    "mediaId": media_id,
                    "videoId": if video_id.is_empty() { None } else { Some(video_id) },
                    "type": kind, "name": name, "poster": poster,
                    "positionSec": pos, "durationSec": dur, "updatedAt": at,
                })
            })
            .collect();
        Ok(json!({ "items": items }))
    }

    // ---- TMDB key --------------------------------------------------------------------------------------------

    fn tmdb_key(&self) -> Option<String> {
        let store = self.credentials.as_ref()?;
        // An unreadable or empty key means TMDB is not configured; the status call reports it as such.
        let Ok(Some(secret)) = store.get(TMDB_ACCOUNT) else {
            return None;
        };
        let Ok(text) = secret.expose_str() else {
            return None;
        };
        Some(text.to_owned()).filter(|s| !s.is_empty())
    }

    pub fn tmdb_status(&self) -> Value {
        json!({ "configured": self.tmdb_key().is_some(), "available": self.credentials.is_some() })
    }

    /// Set or clear the TMDB key (`null` clears).
    pub fn tmdb_set(&self, key: Option<&str>) -> Result<Value> {
        let store = self.credentials.as_ref().ok_or_else(|| {
            LibraryError::new(
                "credentials_unavailable",
                "no credential store on this system",
            )
        })?;
        match key.map(str::trim).filter(|k| !k.is_empty()) {
            Some(key) => {
                if key.len() > 1024 || !key.chars().all(|c| c.is_ascii_graphic()) {
                    return Err(LibraryError::new(
                        "invalid_input",
                        "that does not look like a TMDB key",
                    ));
                }
                store
                    .set_str(TMDB_ACCOUNT, key)
                    .map_err(|e| LibraryError::new("credentials", e.to_string()))?;
            }
            None => {
                store
                    .delete(TMDB_ACCOUNT)
                    .map_err(|e| LibraryError::new("credentials", e.to_string()))?;
            }
        }
        Ok(self.tmdb_status())
    }

    fn tmdb_get(&self, key: &str, path: &str) -> std::result::Result<Value, String> {
        let url = format!("https://{TMDB_HOST}/3/{path}");
        // A v4 read token is a long JWT sent as a bearer; a v3 key is a query parameter.
        let req = if key.len() > 64 {
            rightkit_http::Request::get(url).bearer(key)
        } else {
            let sep = if path.contains('?') { '&' } else { '?' };
            rightkit_http::Request::get(format!(
                "{url}{sep}api_key={}",
                rightkit_http::percent_encode(key)
            ))
            .redact_value(key)
        };
        let response = self
            .tmdb_http
            .send(&req.header("Accept", "application/json"))
            .map_err(|e| e.to_string())?;
        serde_json::from_slice(&response.body).map_err(|e| e.to_string())
    }

    /// Providers for one IMDb-id title in `region`: `[{ providerId, providerName, kind }]`.
    fn providers_for(&self, key: &str, imdb_id: &str, kind: &str, region: &str) -> Vec<Value> {
        let Ok(found) = self.tmdb_get(key, &format!("find/{imdb_id}?external_source=imdb_id"))
        else {
            return Vec::new();
        };
        let (bucket, path_kind) = if kind == "series" {
            ("tv_results", "tv")
        } else {
            ("movie_results", "movie")
        };
        let Some(tmdb_id) = found
            .get(bucket)
            .and_then(|r| r.get(0))
            .and_then(|r| r.get("id"))
            .and_then(Value::as_u64)
        else {
            return Vec::new();
        };
        let Ok(providers) = self.tmdb_get(key, &format!("{path_kind}/{tmdb_id}/watch/providers"))
        else {
            return Vec::new();
        };
        provider_offers(&providers, region)
    }

    /// Unified search over catalogue results the caller already fetched (merged by id only), plus TMDB providers
    /// for the first few IMDb-id titles when a key is set. Returns the contract's `{ results, providers }`.
    pub fn unified(&self, catalogue_results: Vec<Value>, region: Option<&str>) -> Value {
        let results = catalogue_results;
        let mut providers = Map::new();
        let region = region
            .filter(|r| r.len() == 2 && r.chars().all(|c| c.is_ascii_alphabetic()))
            .map(str::to_ascii_uppercase);
        if let (Some(key), Some(region)) = (self.tmdb_key(), region) {
            let lookups: Vec<(String, String)> = results
                .iter()
                .filter_map(|r| {
                    let id = r.get("id")?.as_str()?;
                    let kind = r.get("type")?.as_str()?;
                    is_imdb_id(id).then(|| (id.to_owned(), kind.to_owned()))
                })
                .take(PROVIDER_LOOKUPS)
                .collect();
            let found: Vec<(String, Vec<Value>)> = std::thread::scope(|scope| {
                let handles: Vec<_> = lookups
                    .iter()
                    .map(|(id, kind)| {
                        let key = &key;
                        let region = &region;
                        scope.spawn(move || (id.clone(), self.providers_for(key, id, kind, region)))
                    })
                    .collect();
                handles
                    .into_iter()
                    // A panicking lookup contributes no providers; the catalogue results are unaffected.
                    .filter_map(|h| h.join().ok())
                    .collect()
            });
            for (id, offers) in found {
                if !offers.is_empty() {
                    providers.insert(id, Value::Array(offers));
                }
            }
        }
        json!({ "results": results, "providers": providers })
    }
}

fn finished(position: f64, duration: f64) -> bool {
    duration > 0.0 && position >= duration * FINISHED
}

fn resumable(position: f64, duration: f64) -> bool {
    position >= MIN_RESUME_SEC && (duration <= 0.0 || position < duration * FINISHED)
}

pub fn is_imdb_id(id: &str) -> bool {
    id.len() > 2 && id.starts_with("tt") && id[2..].chars().all(|c| c.is_ascii_digit())
}

/// TMDB's `watch/providers` answer for one region, flattened.
pub fn provider_offers(answer: &Value, region: &str) -> Vec<Value> {
    let Some(entry) = answer.get("results").and_then(|r| r.get(region)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for kind in ["flatrate", "free", "ads", "rent", "buy"] {
        for p in entry
            .get(kind)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (Some(id), Some(name)) = (
                p.get("provider_id").and_then(Value::as_u64),
                p.get("provider_name").and_then(Value::as_str),
            ) else {
                continue;
            };
            if seen.insert((id, kind)) {
                out.push(json!({ "providerId": id, "providerName": name, "kind": kind }));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib() -> (tempfile::TempDir, Library) {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::open(&dir.path().join("library.db"), None, "test").unwrap();
        (dir, lib)
    }

    // rk-test: pure
    #[test]
    fn history_is_https_only_deduplicated_and_newest_first() {
        let (_d, lib) = lib();
        assert!(lib
            .record_history(&json!({"serviceId": "a", "url": "http://x.example/"}))
            .is_err());
        assert!(lib
            .record_history(&json!({"serviceId": "a", "url": "https://x.example/#frag"}))
            .is_err());
        lib.record_history(
            &json!({"serviceId": "a", "url": "https://x.example/1", "title": "One"}),
        )
        .unwrap();
        lib.record_history(&json!({"serviceId": "b", "url": "https://y.example/2"}))
            .unwrap();
        lib.record_history(
            &json!({"serviceId": "a", "url": "https://x.example/1", "title": "One"}),
        )
        .unwrap();
        let items = lib.history(None).unwrap()["items"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["url"], "https://x.example/1");
    }

    // rk-test: pure
    #[test]
    fn watchlist_round_trips() {
        let (_d, lib) = lib();
        lib.watchlist_add(
            &json!({"id": "tt1", "type": "movie", "name": "A", "poster": "javascript:x"}),
        )
        .unwrap();
        let items = lib.watchlist().unwrap()["items"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(items.len(), 1);
        assert!(items[0]["poster"].is_null());
        lib.watchlist_remove("tt1").unwrap();
        assert!(lib.watchlist().unwrap()["items"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    // rk-test: pure
    #[test]
    fn progress_resumes_only_unfinished_titles() {
        let (_d, lib) = lib();
        let save = |id: &str, pos: f64| {
            lib.save_progress(&json!({"mediaId": id, "type": "movie", "name": id, "positionSec": pos, "durationSec": 1000.0}))
                .unwrap()
        };
        save("tt1", 500.0);
        save("tt2", 990.0);
        save("tt3", 5.0);
        assert_eq!(lib.resume_position("tt1", None).unwrap(), Some(500.0));
        assert_eq!(lib.resume_position("tt2", None).unwrap(), None);
        let items = lib.progress().unwrap()["items"].as_array().unwrap().clone();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["mediaId"], "tt1");
        assert!(lib.save_progress(&json!({"mediaId": "x", "type": "movie", "name": "x", "positionSec": -1, "durationSec": 1})).is_err());
    }

    // rk-test: pure
    #[test]
    fn what_was_watched_is_counted_once_and_can_be_changed() {
        let (_d, lib) = lib();
        let save = |pos: f64| {
            lib.save_progress(&json!({"mediaId": "tt1", "type": "series", "videoId": "tt1:1:1", "name": "A", "positionSec": pos, "durationSec": 1000.0}))
                .unwrap()
        };
        let list = || {
            lib.watched(Some("tt1")).unwrap()["items"]
                .as_array()
                .unwrap()
                .clone()
        };
        save(500.0);
        assert!(list().is_empty());
        save(960.0);
        save(990.0);
        assert_eq!(list().len(), 1);
        assert_eq!(list()[0]["plays"], 1);
        save(100.0);
        save(970.0);
        assert_eq!(list()[0]["plays"], 2);

        let set = |ids: Value, on: bool| {
            lib.set_watched(&json!({"mediaId": "tt1", "type": "series", "name": "A", "videoIds": ids, "watched": on}))
                .unwrap()
        };
        set(json!(["tt1:1:1", "tt1:1:2"]), true);
        assert_eq!(list().len(), 2);
        set(json!(["tt1:1:1"]), false);
        assert_eq!(list().len(), 1);
        assert_eq!(list()[0]["videoId"], "tt1:1:2");
        save(400.0);
        set(json!(["tt1:1:1"]), true);
        assert_eq!(lib.resume_position("tt1", Some("tt1:1:1")).unwrap(), None);
        assert!(lib.watched(Some("tt2")).unwrap()["items"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    // rk-test: pure
    #[test]
    fn provider_answers_are_flattened_per_region() {
        let answer = json!({"results": {"IN": {
            "flatrate": [{"provider_id": 8, "provider_name": "Netflix"}],
            "rent": [{"provider_id": 2, "provider_name": "Apple TV"}],
        }}});
        let offers = provider_offers(&answer, "IN");
        assert_eq!(offers.len(), 2);
        assert_eq!(offers[0]["kind"], "flatrate");
        assert!(provider_offers(&answer, "US").is_empty());
        assert!(is_imdb_id("tt0111161"));
        assert!(!is_imdb_id("tmdb:1"));
    }

    // rk-test: pure
    #[test]
    fn unified_without_key_returns_results_only() {
        let (_d, lib) = lib();
        let out = lib.unified(
            vec![json!({"id": "tt1", "type": "movie", "name": "A"})],
            Some("in"),
        );
        assert_eq!(out["results"].as_array().unwrap().len(), 1);
        assert!(out["providers"].as_object().unwrap().is_empty());
    }
}
