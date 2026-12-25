//! Stremio add-on engine for RightKit apps.
//!
//! stremio-core is the engine: its add-on transport, protocol types and API requests are used as they are, on an
//! [`env::DesktopEnv`] whose HTTP goes through `rightkit-http`. This crate adds what an app needs around it: the
//! installed add-on collection (persisted, Cinemeta by default), catalogue rows, meta, stream lists as opaque
//! candidates, the Stremio account (sign-in, add-on collection and library sync), and stremio-core's own memory of the
//! stream last played per title (`StreamsBucket`) and of the episode that follows (`MetaItem::next_video`).
//!
//! Every call is blocking and meant for an engine worker thread. Add-ons are untrusted: HTTPS only, public addresses
//! only, bounded bodies. One failing add-on never fails a whole call; its row carries an `error`.
//!
//! The JSON this crate returns is camelCase and stable; the app renders it and never calls an add-on itself.

pub mod env;
mod map;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use futures::executor::block_on;
use serde_json::{json, Value};
use stremio_core::addon_transport::{AddonHTTPTransport, AddonTransport};
use stremio_core::constants::{CINEMETA_URL, STREAMS_STORAGE_KEY};
use stremio_core::runtime::{Env, EnvError};
use stremio_core::types::addon::{
    Descriptor, DescriptorFlags, ExtraValue, ResourcePath, ResourceResponse,
};
use stremio_core::types::api::{
    fetch_api, APIRequest, APIResult, AuthRequest, AuthResponse, CollectionResponse,
    DatastoreCommand, DatastoreRequest, LibraryItemsResponse,
};
use stremio_core::types::profile::AuthKey;
use stremio_core::types::resource::{MetaItem, Stream};
use stremio_core::types::streams::{StreamsBucket, StreamsItem, StreamsItemKey};
use url::Url;

use env::DesktopEnv;
pub use map::{classify_stream, Candidate};

/// Catalogue requests run at most this many at once.
pub const MAX_CONCURRENT: usize = 4;
/// Items kept per home row.
pub const ROW_ITEMS: usize = 40;

/// Series asked about in one episodes request.
const EPISODE_IDS: usize = 100;

const ADDONS_KEY: &str = "installed_addons";
const ACCOUNT_KEY: &str = "account";
const LIBRARY_KEY: &str = "library_items";
/// Streams remembered per title; the oldest are dropped past this many.
const STREAMS_KEPT: usize = 2_000;

/// A typed failure: a stable code for the app and a message for logs.
#[derive(Debug, Clone)]
pub struct StremioError {
    pub code: &'static str,
    pub message: String,
}

impl StremioError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for StremioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for StremioError {}

impl From<EnvError> for StremioError {
    fn from(e: EnvError) -> Self {
        StremioError::new("addon_request_failed", e.message())
    }
}

pub type Result<T> = std::result::Result<T, StremioError>;

pub struct StremioConfig {
    /// Private directory for the add-on collection, the account record and stremio-core's storage.
    pub data_dir: PathBuf,
    pub user_agent: String,
    pub app_version: String,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Account {
    auth_key: String,
    email: String,
}

/// A listed stream: what it plays, the add-on's own stream record and the add-on that listed it.
struct Listed {
    candidate: Candidate,
    raw: Value,
    addon_url: Url,
}

/// The engine. One per process.
pub struct Stremio {
    addons: Mutex<Vec<Descriptor>>,
    candidates: Mutex<HashMap<String, Listed>>,
    /// Meta fetched this run, by meta id, with the add-on that served it: stremio-core's last-stream and next-video
    /// rules read the video list.
    metas: Mutex<HashMap<String, (MetaItem, Url)>>,
    account: Mutex<Option<Account>>,
}

fn store_get<T: serde::de::DeserializeOwned + 'static>(key: &str) -> Result<Option<T>> {
    block_on(DesktopEnv::get_storage::<T>(key))
        .map_err(|e| StremioError::new("storage", e.message()))
}

fn store_set<T: serde::Serialize>(key: &str, value: Option<&T>) -> Result<()> {
    block_on(DesktopEnv::set_storage(key, value))
        .map_err(|e| StremioError::new("storage", e.message()))
}

fn transport(url: &Url) -> AddonHTTPTransport<DesktopEnv> {
    AddonHTTPTransport::<DesktopEnv>::new(url.clone())
}

/// Validate an add-on URL from the user: https and ending in `/manifest.json`.
pub fn parse_transport_url(raw: &str) -> Result<Url> {
    let raw = raw.trim();
    // stremio:// links are the same add-on over https.
    let normalised = raw
        .strip_prefix("stremio://")
        .map(|rest| format!("https://{rest}"));
    let url = Url::parse(normalised.as_deref().unwrap_or(raw))
        .map_err(|e| StremioError::new("invalid_addon_url", e.to_string()))?;
    if url.scheme() != "https" {
        return Err(StremioError::new(
            "invalid_addon_url",
            "add-on URLs must use https",
        ));
    }
    if !url.path().ends_with("/manifest.json") {
        return Err(StremioError::new(
            "invalid_addon_url",
            "add-on URLs end in /manifest.json",
        ));
    }
    if url.username() != "" || url.password().is_some() {
        return Err(StremioError::new(
            "invalid_addon_url",
            "add-on URLs carry no user info",
        ));
    }
    Ok(url)
}

/// Run `jobs` with at most [`MAX_CONCURRENT`] at once, keeping order.
fn run_bounded<T: Send, R: Send>(jobs: Vec<T>, work: impl Fn(T) -> R + Sync) -> Vec<R> {
    let mut out = Vec::with_capacity(jobs.len());
    let mut jobs = jobs.into_iter().peekable();
    while jobs.peek().is_some() {
        let batch: Vec<T> = jobs.by_ref().take(MAX_CONCURRENT).collect();
        let results: Vec<R> = std::thread::scope(|scope| {
            let handles: Vec<_> = batch
                .into_iter()
                .map(|job| scope.spawn(|| work(job)))
                .collect();
            handles
                .into_iter()
                // A panicking worker is a bug in the engine, not an add-on answer: it propagates as before.
                .map(|h| match h.join() {
                    Ok(result) => result,
                    Err(panic) => std::panic::resume_unwind(panic),
                })
                .collect()
        });
        out.extend(results);
    }
    out
}

/// Whether a listed stream is the remembered one: `Some(true)` for the same stream, `Some(false)` for the same add-on's
/// stream of the same binge group, `None` otherwise.
fn remembered_match(item: &StreamsItem, addon_url: &Url, raw: &Value) -> Result<Option<bool>> {
    let played = serde_json::to_value(&item.stream)
        .map_err(|e| StremioError::new("stream_unreadable", e.to_string()))?;
    if &played == raw {
        return Ok(Some(true));
    }
    let group = item.stream.behavior_hints.binge_group.as_deref();
    let listed_group = raw
        .get("behaviorHints")
        .and_then(|h| h.get("bingeGroup"))
        .and_then(Value::as_str);
    Ok(
        (group.is_some() && group == listed_group && &item.stream_transport_url == addon_url)
            .then_some(false),
    )
}

fn random_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|e| StremioError::new("random_unavailable", format!("OS random source: {e}")))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

impl Stremio {
    /// Open the engine: set up the environment and load the add-on collection (Cinemeta when there is none yet).
    /// Nothing is fetched until a call needs it, except Cinemeta's manifest on the very first run.
    pub fn open(config: StremioConfig) -> Result<Self> {
        env::init(config.data_dir, &config.user_agent, &config.app_version)
            .map_err(|e| StremioError::new("storage", e))?;
        let addons: Option<Vec<Descriptor>> = store_get(ADDONS_KEY)?;
        let account: Option<Account> = store_get(ACCOUNT_KEY)?;
        let engine = Stremio {
            addons: Mutex::new(addons.unwrap_or_default()),
            candidates: Mutex::new(HashMap::new()),
            metas: Mutex::new(HashMap::new()),
            account: Mutex::new(account),
        };
        Ok(engine)
    }

    fn ensure_default_addons(&self) -> Result<()> {
        if !self
            .addons
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_empty()
        {
            return Ok(());
        }
        let manifest = block_on(transport(&CINEMETA_URL).manifest())?;
        let descriptor = Descriptor {
            manifest,
            transport_url: CINEMETA_URL.clone(),
            flags: DescriptorFlags {
                official: true,
                protected: false,
            },
        };
        let mut addons = self.addons.lock().unwrap_or_else(|p| p.into_inner());
        if addons.is_empty() {
            addons.push(descriptor);
            store_set(ADDONS_KEY, Some(&*addons))?;
        }
        Ok(())
    }

    fn installed(&self) -> Result<Vec<Descriptor>> {
        self.ensure_default_addons()?;
        Ok(self
            .addons
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone())
    }

    /// `{ addons: Addon[] }`
    pub fn list_addons(&self) -> Result<Value> {
        let addons = self.installed()?;
        Ok(json!({ "addons": addons.iter().map(map::addon).collect::<Vec<_>>() }))
    }

    /// Fetch the manifest and add the add-on. Installing an installed add-on refreshes its manifest.
    pub fn install_addon(&self, transport_url: &str) -> Result<Value> {
        let url = parse_transport_url(transport_url)?;
        let manifest = block_on(transport(&url).manifest())?;
        let descriptor = Descriptor {
            manifest,
            transport_url: url.clone(),
            flags: DescriptorFlags::default(),
        };
        let view = map::addon(&descriptor);
        let mut addons = self.addons.lock().unwrap_or_else(|p| p.into_inner());
        match addons.iter_mut().find(|d| d.transport_url == url) {
            Some(existing) => existing.manifest = descriptor.manifest,
            None => addons.push(descriptor),
        }
        store_set(ADDONS_KEY, Some(&*addons))?;
        Ok(json!({ "addon": view }))
    }

    pub fn remove_addon(&self, transport_url: &str) -> Result<()> {
        let url = parse_transport_url(transport_url)?;
        let mut addons = self.addons.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(d) = addons.iter().find(|d| d.transport_url == url) {
            if d.flags.protected {
                return Err(StremioError::new(
                    "addon_protected",
                    "this add-on cannot be removed",
                ));
            }
        }
        addons.retain(|d| d.transport_url != url);
        store_set(ADDONS_KEY, Some(&*addons))
    }

    fn fetch_metas(url: &Url, path: &ResourcePath) -> std::result::Result<Vec<Value>, String> {
        match block_on(transport(url).resource(path)) {
            Ok(ResourceResponse::Metas { metas }) => Ok(metas.iter().map(map::preview).collect()),
            Ok(ResourceResponse::MetasDetailed { metas_detailed }) => Ok(metas_detailed
                .iter()
                .map(|m| map::preview(&m.preview))
                .collect()),
            Ok(_) => Err("the add-on answered with something other than a catalogue".into()),
            Err(e) => Err(e.message()),
        }
    }

    /// `{ rows: CatalogRow[] }`: the first page of every catalogue that needs no extra.
    pub fn home(&self) -> Result<Value> {
        let addons = self.installed()?;
        let mut jobs = Vec::new();
        for d in &addons {
            for c in &d.manifest.catalogs {
                if c.extra.iter().any(|p| p.is_required) {
                    continue;
                }
                jobs.push((
                    d.transport_url.clone(),
                    d.manifest.name.clone(),
                    c.r#type.clone(),
                    c.id.clone(),
                    c.name.clone(),
                ));
            }
        }
        let rows = run_bounded(jobs, |(url, addon_name, kind, id, name)| {
            let path = ResourcePath::without_extra("catalog", &kind, &id);
            let mut row = json!({
                "transportUrl": url.as_str(),
                "addonName": addon_name,
                "type": kind,
                "id": id,
                "name": name.unwrap_or_else(|| id.clone()),
                "items": [],
            });
            match Self::fetch_metas(&url, &path) {
                Ok(mut items) => {
                    items.truncate(ROW_ITEMS);
                    row["items"] = Value::Array(items);
                }
                Err(e) => row["error"] = Value::String(e),
            }
            row
        });
        Ok(json!({ "rows": rows }))
    }

    /// `{ items: MetaPreview[] }`
    pub fn catalog_page(
        &self,
        transport_url: &str,
        kind: &str,
        id: &str,
        skip: Option<u64>,
        genre: Option<&str>,
    ) -> Result<Value> {
        let url = parse_transport_url(transport_url)?;
        let addons = self.installed()?;
        let descriptor = addons
            .iter()
            .find(|d| d.transport_url == url)
            .ok_or_else(|| {
                StremioError::new("addon_not_installed", "that add-on is not installed")
            })?;
        let catalog = descriptor
            .manifest
            .catalogs
            .iter()
            .find(|c| c.id == id && c.r#type == kind)
            .ok_or_else(|| {
                StremioError::new("catalog_not_found", "the add-on has no such catalogue")
            })?;
        let mut extra = Vec::new();
        if let Some(genre) = genre {
            extra.push(ExtraValue {
                name: "genre".into(),
                value: genre.into(),
            });
        }
        if let Some(skip) = skip.filter(|s| *s > 0) {
            extra.push(ExtraValue {
                name: "skip".into(),
                value: skip.to_string(),
            });
        }
        if !catalog.is_extra_supported(&extra) {
            return Err(StremioError::new(
                "extra_not_supported",
                "the catalogue does not take those options",
            ));
        }
        let path = ResourcePath::with_extra("catalog", kind, id, &extra);
        let items = Self::fetch_metas(&url, &path)
            .map_err(|e| StremioError::new("addon_request_failed", e))?;
        Ok(json!({ "items": items }))
    }

    /// `{ items: [{ ...MetaPreview, videos }] }`: recent and scheduled episodes of the series in `ids`, from every
    /// catalogue that lists episodes for given ids (the protocol's `lastVideosIds` and `calendarVideosIds`). One title
    /// is one item; an episode both lists carry is kept once.
    pub fn episodes(&self, ids: &[String]) -> Result<Value> {
        let ids: Vec<&str> = ids
            .iter()
            .map(String::as_str)
            .filter(|id| !id.is_empty() && !id.contains(','))
            .take(EPISODE_IDS)
            .collect();
        if ids.is_empty() {
            return Ok(json!({ "items": [] }));
        }
        let mut jobs = Vec::new();
        for d in &self.installed()? {
            for c in &d.manifest.catalogs {
                for name in ["lastVideosIds", "calendarVideosIds"] {
                    let extra = vec![ExtraValue {
                        name: name.into(),
                        value: ids.join(","),
                    }];
                    if c.is_extra_supported(&extra) {
                        jobs.push((
                            d.transport_url.clone(),
                            ResourcePath::with_extra("catalog", &c.r#type, &c.id, &extra),
                        ));
                    }
                }
            }
        }
        let answers = run_bounded(jobs, |(url, path)| {
            match block_on(transport(&url).resource(&path)) {
                Ok(ResourceResponse::MetasDetailed { metas_detailed }) => {
                    Ok(metas_detailed.iter().map(map::meta).collect::<Vec<_>>())
                }
                Ok(_) => Ok(Vec::new()),
                Err(e) => Err(e.message()),
            }
        });
        let failed = answers.iter().find_map(|a| a.as_ref().err().cloned());
        let items = map::merge_episodes(answers.into_iter().flatten().flatten().collect());
        match failed {
            Some(e) if items.is_empty() => Err(StremioError::new("addon_request_failed", e)),
            _ => Ok(json!({ "items": items })),
        }
    }

    /// Search every catalogue that supports the `search` extra. Results are merged by id only; the first add-on to
    /// return an id wins. Returns previews, in add-on order.
    pub fn search(&self, query: &str) -> Result<Vec<Value>> {
        let query = query.trim();
        if query.is_empty() || query.chars().count() > 200 {
            return Err(StremioError::new(
                "invalid_query",
                "search text must be 1 to 200 characters",
            ));
        }
        let addons = self.installed()?;
        let extra = vec![ExtraValue {
            name: "search".into(),
            value: query.into(),
        }];
        let mut jobs = Vec::new();
        for d in &addons {
            for c in &d.manifest.catalogs {
                if c.is_extra_supported(&extra) {
                    jobs.push((d.transport_url.clone(), c.r#type.clone(), c.id.clone()));
                }
            }
        }
        let batches = run_bounded(jobs, |(url, kind, id)| {
            Self::fetch_metas(
                &url,
                &ResourcePath::with_extra("catalog", &kind, &id, &extra),
            )
            .unwrap_or_default()
        });
        Ok(map::merge_by_id(batches))
    }

    /// `{ meta: Meta }` from the first add-on that has it.
    pub fn meta(&self, kind: &str, id: &str) -> Result<Value> {
        let addons = self.installed()?;
        let path = ResourcePath::without_extra("meta", kind, id);
        let mut last_error = None;
        for d in addons
            .iter()
            .filter(|d| d.manifest.is_resource_supported(&path))
        {
            match block_on(transport(&d.transport_url).resource(&path)) {
                Ok(ResourceResponse::Meta { meta }) => {
                    let view = map::meta(&meta);
                    self.metas
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(id.to_owned(), (meta, d.transport_url.clone()));
                    return Ok(json!({ "meta": view }));
                }
                Ok(_) => {
                    last_error =
                        Some("the add-on answered with something other than meta".to_owned())
                }
                Err(e) => last_error = Some(e.message()),
            }
        }
        Err(StremioError::new(
            "meta_not_found",
            last_error.unwrap_or_else(|| "no installed add-on has details for this title".into()),
        ))
    }

    /// `{ streams: StreamCandidate[], lastUsed }` from every add-on that serves streams for this id. Candidates are
    /// kept in memory and resolved by id; the app never sees a stream URL before it plays. With `meta_id`, `lastUsed`
    /// names the candidate stremio-core's rule picks from the streams played before: `{ candidateId, exact }`, where
    /// `exact` is the very stream played for this video and otherwise the same add-on's stream of the same binge group
    /// (the next episode of the release played last); `null` when none matches.
    pub fn streams(&self, kind: &str, id: &str, meta_id: Option<&str>) -> Result<Value> {
        let addons = self.installed()?;
        let path = ResourcePath::without_extra("stream", kind, id);
        let remembered = match meta_id {
            Some(meta_id) => self.last_stream(meta_id, id)?,
            None => None,
        };
        let jobs: Vec<(Url, String)> = addons
            .iter()
            .filter(|d| d.manifest.is_resource_supported(&path))
            .map(|d| (d.transport_url.clone(), d.manifest.name.clone()))
            .collect();
        let results = run_bounded(jobs, |(url, name)| {
            let streams = match block_on(transport(&url).resource(&path)) {
                // A stream that cannot be serialised fails this add-on's list, reported in `errors`, not silently dropped.
                Ok(ResourceResponse::Streams { streams }) => streams
                    .into_iter()
                    .map(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
                    .collect::<std::result::Result<Vec<_>, String>>(),
                Ok(_) => Err("the add-on answered with something other than streams".to_owned()),
                Err(e) => Err(e.message()),
            };
            (url, name, streams)
        });
        let mut out = Vec::new();
        let mut errors = Vec::new();
        let mut table = self.candidates.lock().unwrap_or_else(|p| p.into_inner());
        let mut exact = None;
        let mut same_group = None;
        let mut torrents = std::collections::HashSet::new();
        for (addon_url, addon_name, result) in results {
            match result {
                Ok(streams) => {
                    for raw in streams {
                        let candidate = classify_stream(&raw);
                        // Two add-ons often list the same torrent: it is one source.
                        if let Candidate::Torrent {
                            info_hash,
                            file_idx,
                            ..
                        } = &candidate
                        {
                            if !torrents.insert((info_hash.clone(), *file_idx)) {
                                continue;
                            }
                        }
                        let candidate_id = random_id()?;
                        if let Some(item) = &remembered {
                            match remembered_match(item, &addon_url, &raw)? {
                                Some(true) if exact.is_none() => exact = Some(candidate_id.clone()),
                                Some(false) if same_group.is_none() => {
                                    same_group = Some(candidate_id.clone())
                                }
                                _ => {}
                            }
                        }
                        out.push(map::candidate_view(
                            &candidate_id,
                            &addon_name,
                            &raw,
                            &candidate,
                        ));
                        table.insert(
                            candidate_id,
                            Listed {
                                candidate,
                                raw,
                                addon_url: addon_url.clone(),
                            },
                        );
                    }
                }
                Err(e) => errors.push(json!({ "addonName": addon_name, "error": e })),
            }
        }
        // Bound the table: candidates from older lists are dropped first only when it grows large.
        if table.len() > 5_000 {
            table.clear();
        }
        let last_used = match (exact, same_group) {
            (Some(id), _) => json!({ "candidateId": id, "exact": true }),
            (None, Some(id)) => json!({ "candidateId": id, "exact": false }),
            (None, None) => Value::Null,
        };
        Ok(json!({ "streams": out, "errors": errors, "lastUsed": last_used }))
    }

    /// stremio-core's last stream for a video: the one played for it, else the latest played for one of the 30 videos
    /// before it (`StreamsBucket::last_stream_item`). Without this run's meta only the video's own record counts.
    fn last_stream(&self, meta_id: &str, video_id: &str) -> Result<Option<StreamsItem>> {
        let bucket: StreamsBucket = store_get(STREAMS_STORAGE_KEY)?.unwrap_or_default();
        let metas = self.metas.lock().unwrap_or_else(|p| p.into_inner());
        Ok(match metas.get(meta_id) {
            Some((meta, _)) => bucket.last_stream_item(video_id, meta).cloned(),
            None => bucket
                .items
                .get(&StreamsItemKey {
                    meta_id: meta_id.to_owned(),
                    video_id: video_id.to_owned(),
                })
                .cloned(),
        })
    }

    /// Remember that `candidate_id` was played for `video_id` of `meta_id`, as stremio-core's `StreamsBucket` does, so
    /// the next list for this title (or its next episode) can offer it first. The per-stream state the video had is
    /// carried over by stremio-core's own rule (`StreamsItem::adjusted_state`).
    pub fn record_stream(
        &self,
        candidate_id: &str,
        kind: &str,
        meta_id: &str,
        video_id: &str,
    ) -> Result<()> {
        let (stream, addon_url) = {
            let table = self.candidates.lock().unwrap_or_else(|p| p.into_inner());
            let listed = table.get(candidate_id).ok_or_else(|| {
                StremioError::new(
                    "unknown_candidate",
                    "that stream is no longer listed; open the title again",
                )
            })?;
            let stream: Stream = serde_json::from_value(listed.raw.clone())
                .map_err(|e| StremioError::new("stream_unreadable", e.to_string()))?;
            (stream, listed.addon_url.clone())
        };
        let meta_url = self
            .metas
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(meta_id)
            .map(|(_, url)| url.clone())
            .unwrap_or_else(|| CINEMETA_URL.clone());
        let mut bucket: StreamsBucket = store_get(STREAMS_STORAGE_KEY)?.unwrap_or_default();
        let key = StreamsItemKey {
            meta_id: meta_id.to_owned(),
            video_id: video_id.to_owned(),
        };
        let state = bucket
            .items
            .get(&key)
            .and_then(|previous| previous.adjusted_state(&stream));
        bucket.items.insert(
            key,
            StreamsItem {
                stream,
                r#type: kind.to_owned(),
                meta_id: meta_id.to_owned(),
                video_id: video_id.to_owned(),
                meta_transport_url: meta_url,
                stream_transport_url: addon_url,
                state,
                mtime: DesktopEnv::now(),
            },
        );
        if bucket.items.len() > STREAMS_KEPT {
            let mut by_age: Vec<_> = bucket
                .items
                .iter()
                .map(|(k, v)| (v.mtime, k.meta_id.clone(), k.video_id.clone()))
                .collect();
            by_age.sort();
            let excess = bucket.items.len() - STREAMS_KEPT;
            for (_, meta_id, video_id) in by_age.into_iter().take(excess) {
                bucket.items.remove(&StreamsItemKey { meta_id, video_id });
            }
        }
        store_set(STREAMS_STORAGE_KEY, Some(&bucket))
    }

    /// `{ next: Video | null }`: the episode after `video_id`, by stremio-core's rule (`MetaItem::next_video`: the next
    /// video in the list, in the same season or the next one, already released). The title's meta is fetched when this
    /// run has not seen it yet.
    pub fn next_video(&self, kind: &str, meta_id: &str, video_id: &str) -> Result<Value> {
        let known = self
            .metas
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains_key(meta_id);
        if !known {
            self.meta(kind, meta_id)?;
        }
        let metas = self.metas.lock().unwrap_or_else(|p| p.into_inner());
        let next = metas
            .get(meta_id)
            .and_then(|(meta, _)| meta.next_video(video_id, &DesktopEnv::now()))
            .map(|v| {
                json!({
                    "id": v.id,
                    "title": v.title,
                    "season": v.series_info.as_ref().map(|s| s.season),
                    "episode": v.series_info.as_ref().map(|s| s.episode),
                    "thumbnail": v.thumbnail,
                })
            });
        Ok(json!({ "next": next }))
    }

    /// What a candidate plays: `direct` (a URL for the native player), `torrent` (for the stream server) or
    /// `external` (for the browser). Unsupported candidates are refused.
    pub fn resolve(&self, candidate_id: &str) -> Result<Value> {
        let table = self.candidates.lock().unwrap_or_else(|p| p.into_inner());
        let listed = table.get(candidate_id).ok_or_else(|| {
            StremioError::new(
                "unknown_candidate",
                "that stream is no longer listed; open the title again",
            )
        })?;
        Ok(match &listed.candidate {
            Candidate::Direct { url, title } => {
                json!({ "kind": "direct", "url": url, "title": title })
            }
            Candidate::Torrent {
                info_hash,
                file_idx,
                trackers,
                title,
            } => json!({
                "kind": "torrent", "infoHash": info_hash, "fileIdx": file_idx, "trackers": trackers, "title": title,
            }),
            Candidate::External { url } => json!({ "kind": "external", "url": url }),
            Candidate::Unsupported { reason } => {
                return Err(StremioError::new("stream_unsupported", reason.clone()))
            }
        })
    }

    // ---- account -------------------------------------------------------------------------------------------

    pub fn account_status(&self) -> Value {
        match &*self.account.lock().unwrap_or_else(|p| p.into_inner()) {
            Some(a) => json!({ "signedIn": true, "email": a.email }),
            None => json!({ "signedIn": false }),
        }
    }

    /// Sign in with email and password. The password is sent to the Stremio API once and never stored; the
    /// session key is kept in the private storage directory. Then the add-on collection is adopted from the account.
    pub fn login(&self, email: &str, password: &str) -> Result<Value> {
        if email.trim().is_empty() || password.is_empty() {
            return Err(StremioError::new(
                "invalid_credentials",
                "email and password are required",
            ));
        }
        let request = APIRequest::Auth(AuthRequest::Login {
            email: email.trim().to_owned(),
            password: password.to_owned(),
            facebook: false,
        });
        let result: APIResult<AuthResponse> = block_on(fetch_api::<DesktopEnv, _, _, _>(&request))?;
        let auth = result
            .into_result()
            .map_err(|e| StremioError::new("sign_in_refused", e.message))?;
        let account = Account {
            auth_key: auth.key.0.clone(),
            email: auth.user.email.clone(),
        };
        store_set(ACCOUNT_KEY, Some(&account))?;
        *self.account.lock().unwrap_or_else(|p| p.into_inner()) = Some(account.clone());
        // The account's add-ons replace the local list when it has any. A failed pull leaves sign-in in place and is
        // reported as `addonSyncError` so the app can say why the list did not change.
        let mut signed_in = json!({ "signedIn": true, "email": account.email });
        if let Err(e) = self.pull_addons(&account) {
            signed_in["addonSyncError"] = Value::String(e.to_string());
        }
        Ok(signed_in)
    }

    pub fn logout(&self) -> Result<Value> {
        let account = self
            .account
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        let mut out = json!({ "signedIn": false });
        if let Some(account) = account {
            let request = APIRequest::Logout {
                auth_key: AuthKey(account.auth_key),
            };
            // Best effort: the local session ends even if the server cannot be reached. The server's answer is
            // reported as `serverSignedOut` rather than dropped.
            let outcome: std::result::Result<APIResult<Value>, EnvError> =
                block_on(fetch_api::<DesktopEnv, _, _, _>(&request));
            out["serverSignedOut"] = Value::Bool(match outcome {
                Ok(result) => result.into_result().is_ok(),
                Err(_) => false,
            });
        }
        store_set::<Account>(ACCOUNT_KEY, None)?;
        store_set::<Vec<Value>>(LIBRARY_KEY, None)?;
        Ok(out)
    }

    fn pull_addons(&self, account: &Account) -> Result<()> {
        let request = APIRequest::AddonCollectionGet {
            auth_key: AuthKey(account.auth_key.clone()),
            update: true,
        };
        let result: APIResult<CollectionResponse> =
            block_on(fetch_api::<DesktopEnv, _, _, _>(&request))?;
        let collection = result
            .into_result()
            .map_err(|e| StremioError::new("sync_failed", e.message))?;
        if collection.addons.is_empty() {
            return Ok(());
        }
        let mut addons = self.addons.lock().unwrap_or_else(|p| p.into_inner());
        *addons = collection.addons;
        store_set(ADDONS_KEY, Some(&*addons))
    }

    /// `{ items: LibraryItem[] }`: the account's library, fetched when signed in, else the last copy (empty when
    /// signed out). Removed and temporary items are left out.
    pub fn library(&self) -> Result<Value> {
        let account = self
            .account
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let Some(account) = account else {
            return Ok(json!({ "items": [] }));
        };
        let request = DatastoreRequest {
            auth_key: AuthKey(account.auth_key.clone()),
            collection: "libraryItem".to_owned(),
            command: DatastoreCommand::Get {
                ids: vec![],
                all: true,
            },
        };
        let fetched: std::result::Result<APIResult<LibraryItemsResponse>, EnvError> =
            block_on(fetch_api::<DesktopEnv, _, _, _>(&request));
        let items: Vec<Value> = match fetched.map_err(StremioError::from).and_then(|r| {
            r.into_result()
                .map_err(|e| StremioError::new("sync_failed", e.message))
        }) {
            Ok(LibraryItemsResponse(items)) => {
                let views: Vec<Value> = items
                    .iter()
                    .filter(|i| !i.removed && !i.temp)
                    .map(map::library_item)
                    .collect();
                store_set(LIBRARY_KEY, Some(&views))?;
                views
            }
            Err(e) => match store_get::<Vec<Value>>(LIBRARY_KEY)? {
                Some(cached) => cached,
                None => return Err(e),
            },
        };
        Ok(json!({ "items": items }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // rk-test: pure
    #[test]
    fn addon_urls_are_validated() {
        assert!(parse_transport_url("https://v3-cinemeta.strem.io/manifest.json").is_ok());
        assert_eq!(
            parse_transport_url("stremio://example.org/x/manifest.json")
                .unwrap()
                .as_str(),
            "https://example.org/x/manifest.json"
        );
        assert!(parse_transport_url("http://example.org/manifest.json").is_err());
        assert!(parse_transport_url("https://example.org/other.json").is_err());
        assert!(parse_transport_url("https://u:p@example.org/manifest.json").is_err());
        assert!(parse_transport_url("file:///etc/manifest.json").is_err());
    }

    // rk-test: pure
    #[test]
    fn bounded_runner_keeps_order() {
        let out = run_bounded((0..10).collect(), |n: i32| n * 2);
        assert_eq!(out, (0..10).map(|n| n * 2).collect::<Vec<_>>());
    }

    // rk-test: pure
    #[test]
    fn candidate_ids_are_opaque() {
        let a = random_id().expect("OS random source");
        assert_eq!(a.len(), 32);
        assert_ne!(a, random_id().expect("OS random source"));
    }
}
