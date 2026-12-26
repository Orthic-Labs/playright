//! The Stremio add-on engine.
//!
//! stremio-core speaks the protocol: its add-on transport, types and API requests are used as they are, on an
//! [`DesktopEnv`]. `rightkit-stremio` brings what is not Stremio's own: bounded requests, which addresses may be
//! installed, opaque stream candidates and the account's key in the OS credential store. This module joins the two: the
//! installed add-on collection (persisted, Cinemeta by default), catalogue rows, meta, streams, the account and its
//! library, and stremio-core's own memory of the stream last played per title (`StreamsBucket`) and of the episode that
//! follows (`MetaItem::next_video`).
//!
//! Every call is blocking and meant for an engine worker thread. Add-ons are untrusted. One failing add-on never fails a
//! whole call; its row carries an `error`.
//!
//! The JSON returned is camelCase and stable; the UI renders it and never calls an add-on itself.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;

use futures::executor::block_on;
use rightkit_credentials::Store;
pub use rightkit_stremio::StremioError;
use rightkit_stremio::{
    adoptable, classify_stream, inspect_addon, merge_by_id, merge_episodes, meta as meta_view,
    parse_transport_url, preview, resolve, run_bounded, shown, Account, AccountKeeper, Candidate,
    Candidates, Result,
};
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
use stremio_core::types::library::LibraryItem;
use stremio_core::types::profile::AuthKey;
use stremio_core::types::resource::{MetaItem, Stream};
use stremio_core::types::streams::{StreamsBucket, StreamsItem, StreamsItemKey};
use url::Url;

use crate::stremio_env::{self as env, DesktopEnv};

/// Catalogue requests run at most this many at once.
const MAX_CONCURRENT: usize = 4;
/// Items kept per home row.
const ROW_ITEMS: usize = 40;

/// Series asked about in one episodes request.
const EPISODE_IDS: usize = 100;
/// Episodes kept per series in one answer.
const EPISODES_KEPT: usize = 5_000;
/// Add-ons taken over from an account.
const ADDONS_ADOPTED: usize = 200;
/// Listed streams held before the older lists are dropped.
const CANDIDATES_KEPT: usize = 1_000;
/// Title metadata entries kept in memory for next-video and last-stream lookups.
const METAS_KEPT: usize = 32;
/// A name an add-on gives itself is cut to this.
const NAME_CHARS: usize = 100;

const ADDONS_KEY: &str = "installed_addons";
const ACCOUNT_KEY: &str = "account";
/// The account's item in the OS credential store.
const ACCOUNT_SLOT: &str = "stremio-account";
const LIBRARY_KEY: &str = "library_items";
/// Streams remembered per title; the oldest are dropped past this many.
const STREAMS_KEPT: usize = 2_000;

fn request_failed(e: EnvError) -> StremioError {
    StremioError::new("addon_request_failed", e.message())
}

pub struct StremioConfig {
    /// Private directory for the add-on collection, the account record and stremio-core's storage.
    pub data_dir: PathBuf,
    pub user_agent: String,
    pub app_version: String,
    /// The OS credential store. Without one a sign-in lasts only this run.
    pub credentials: Option<Store>,
}

/// Bounded metadata cache so long sessions never accumulate unlimited episode lists in RAM.
#[derive(Default)]
struct MetaCache {
    entries: HashMap<String, (MetaItem, Url)>,
    order: VecDeque<String>,
}

impl MetaCache {
    fn insert(&mut self, id: String, value: (MetaItem, Url), cap: usize) {
        if self.entries.contains_key(&id) {
            self.order.retain(|k| k != &id);
        }
        self.entries.insert(id.clone(), value);
        self.order.push_back(id);
        while self.entries.len() > cap {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            } else {
                break;
            }
        }
    }

    fn get(&self, id: &str) -> Option<&(MetaItem, Url)> {
        self.entries.get(id)
    }

    fn contains_key(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }
}

/// The engine. One per process.
pub struct Stremio {
    addons: Mutex<Vec<Descriptor>>,
    candidates: Mutex<Candidates>,
    /// Meta fetched this run, by meta id, with the add-on that served it: stremio-core's last-stream and next-video
    /// rules read the video list.
    metas: Mutex<MetaCache>,
    account: AccountKeeper,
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

fn json_of<T: serde::Serialize>(item: &T) -> Value {
    serde_json::to_value(item).unwrap_or(Value::Null)
}

fn addon_view(d: &Descriptor) -> Value {
    let catalogs: Vec<Value> = d
        .manifest
        .catalogs
        .iter()
        .map(|c| {
            let required: Vec<String> = c
                .extra
                .iter()
                .filter(|p| p.is_required)
                .map(|p| p.name.clone())
                .collect();
            let genres = c
                .extra
                .iter()
                .find(|p| p.name == "genre")
                .map(|p| p.options.clone());
            json!({
                "type": c.r#type,
                "id": c.id,
                "name": c.name.as_deref().unwrap_or(&c.id),
                "extraRequired": required,
                "genres": genres.unwrap_or_default(),
                "pages": c.extra.iter().any(|p| p.name == "skip"),
            })
        })
        .collect();
    let resources = json_of(&d.manifest.resources);
    let streams = resources.as_array().is_some_and(|all| {
        all.iter()
            .any(|r| r.as_str().or_else(|| r["name"].as_str()) == Some("stream"))
    });
    json!({
        "streams": streams,
        "transportUrl": d.transport_url.as_str(),
        "id": d.manifest.id,
        "name": shown(&d.manifest.name, NAME_CHARS),
        "version": d.manifest.version.to_string(),
        "description": d.manifest.description.as_deref().map(|text| shown(text, 1000)),
        "logo": d.manifest.logo.as_ref().map(|u| u.as_str()),
        "types": d.manifest.types,
        "catalogs": catalogs,
        "official": d.flags.official,
        "protected": d.flags.protected,
        "configurable": d.manifest.behavior_hints.configurable,
    })
}

fn library_view(item: &LibraryItem) -> Value {
    json!({
        "id": item.id,
        "type": item.r#type,
        "name": item.name,
        "poster": item.poster.as_ref().map(|u| u.as_str()),
        "lastWatched": item.state.last_watched.map(|t| t.to_rfc3339()),
        "timeOffsetSec": item.state.time_offset / 1000,
        "durationSec": item.state.duration / 1000,
        "videoId": item.state.video_id,
    })
}

/// Why a listed stream is not played, in words for the person (the codes are `rightkit_stremio::Candidate`'s).
fn in_words(reason: &str) -> &'static str {
    match reason {
        "private_network" => "links to private networks are not played",
        "unsupported_scheme" => "this kind of link is not played",
        "invalid_link" => "the stream link is not valid",
        "invalid_hash" => "the torrent hash is not valid",
        "invalid_youtube_id" => "the YouTube id is not valid",
        "external_not_https" => "only https pages open in the browser",
        "rar" => "RAR archives are not supported",
        "zip" => "ZIP archives are not supported",
        "7zip" => "7-Zip archives are not supported",
        "tar" => "tar archives are not supported",
        "usenet" => "Usenet (NZB) streams are not supported",
        "web_player" => "embedded web players are not supported",
        _ => "this kind of stream is not supported",
    }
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

fn no_longer_listed(e: StremioError) -> StremioError {
    StremioError::new(
        e.code,
        "that stream is no longer listed; open the title again",
    )
}

/// What the UI knows of the account. `sessionOnly`: the OS credential store could not keep it, so it ends with this run.
fn account_view(account: &Account) -> Value {
    json!({ "signedIn": true, "email": account.email(), "sessionOnly": account.session_only() })
}

impl Stremio {
    /// Open the engine: set up the environment and load the add-on collection (Cinemeta when there is none yet).
    /// Nothing is fetched until a call needs it, except Cinemeta's manifest on the very first run.
    pub fn open(config: StremioConfig) -> Result<Self> {
        let storage_error = |e: EnvError| StremioError::new("storage", e.message());
        env::init(config.data_dir, &config.user_agent, &config.app_version)
            .map_err(storage_error)?;
        let addons: Option<Vec<Descriptor>> = store_get(ADDONS_KEY)?;
        let account = AccountKeeper::open(
            env::storage().map_err(storage_error)?.clone(),
            ACCOUNT_KEY,
            config.credentials,
            ACCOUNT_SLOT,
        )?;
        let engine = Stremio {
            addons: Mutex::new(addons.unwrap_or_default()),
            candidates: Mutex::default(),
            metas: Mutex::default(),
            account,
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
        let manifest = block_on(transport(&CINEMETA_URL).manifest()).map_err(request_failed)?;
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
        Ok(json!({ "addons": addons.iter().map(addon_view).collect::<Vec<_>>() }))
    }

    /// Fetch the manifest and add the add-on. Installing an installed add-on refreshes its manifest.
    pub fn install_addon(&self, transport_url: &str) -> Result<Value> {
        let asked = inspect_addon(env::web().map_err(request_failed)?, transport_url)?;
        let url = asked.transport_url().clone();
        let descriptor = Descriptor {
            manifest: serde_json::from_value(asked.manifest().clone())
                .map_err(|e| StremioError::new("invalid_manifest", e.to_string()))?,
            transport_url: url.clone(),
            flags: DescriptorFlags::default(),
        };
        let view = addon_view(&descriptor);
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
            Ok(ResourceResponse::Metas { metas }) => {
                Ok(metas.iter().map(|m| preview(&json_of(m))).collect())
            }
            Ok(ResourceResponse::MetasDetailed { metas_detailed }) => Ok(metas_detailed
                .iter()
                .map(|m| preview(&json_of(&m.preview)))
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
                    shown(&d.manifest.name, NAME_CHARS),
                    c.r#type.clone(),
                    c.id.clone(),
                    c.name.clone(),
                ));
            }
        }
        let rows = run_bounded(MAX_CONCURRENT, jobs, |(url, addon_name, kind, id, name)| {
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
        let answers = run_bounded(MAX_CONCURRENT, jobs, |(url, path)| {
            match block_on(transport(&url).resource(&path)) {
                Ok(ResourceResponse::MetasDetailed { metas_detailed }) => Ok(metas_detailed
                    .iter()
                    .map(|m| meta_view(&json_of(m)))
                    .collect::<Vec<_>>()),
                Ok(_) => Ok(Vec::new()),
                Err(e) => Err(e.message()),
            }
        });
        let failed = answers.iter().find_map(|a| a.as_ref().err().cloned());
        let items = merge_episodes(
            answers.into_iter().flatten().flatten().collect(),
            EPISODE_IDS,
            EPISODES_KEPT,
        );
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
        let batches = run_bounded(MAX_CONCURRENT, jobs, |(url, kind, id)| {
            Self::fetch_metas(
                &url,
                &ResourcePath::with_extra("catalog", &kind, &id, &extra),
            )
            .unwrap_or_default()
        });
        Ok(merge_by_id(batches))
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
                    let view = meta_view(&json_of(&meta));
                    self.metas.lock().unwrap_or_else(|p| p.into_inner()).insert(
                        id.to_owned(),
                        (meta, d.transport_url.clone()),
                        METAS_KEPT,
                    );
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
            .map(|d| (d.transport_url.clone(), shown(&d.manifest.name, NAME_CHARS)))
            .collect();
        let results = run_bounded(MAX_CONCURRENT, jobs, |(url, name)| {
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
        table.make_room(CANDIDATES_KEPT);
        let mut exact = None;
        let mut same_group = None;
        let mut torrents = std::collections::HashSet::new();
        for (addon_url, addon_name, result) in results {
            match result {
                Ok(streams) => {
                    for raw in streams {
                        // Two add-ons often list the same torrent: it is one source.
                        if let Candidate::Torrent {
                            info_hash,
                            file_idx,
                            ..
                        } = classify_stream(&raw)
                        {
                            if !torrents.insert((info_hash, file_idx)) {
                                continue;
                            }
                        }
                        let matched = match &remembered {
                            Some(item) => remembered_match(item, &addon_url, &raw)?,
                            None => None,
                        };
                        let (id, mut view) = table.list(&addon_name, &addon_url, raw)?;
                        match matched {
                            Some(true) if exact.is_none() => exact = Some(id),
                            Some(false) if same_group.is_none() => same_group = Some(id),
                            _ => {}
                        }
                        if let Some(reason) = view["reason"].as_str() {
                            view["reason"] = in_words(reason).into();
                        }
                        out.push(view);
                    }
                }
                Err(e) => errors.push(json!({ "addonName": addon_name, "error": e })),
            }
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
            let listed = table.get(candidate_id).map_err(no_longer_listed)?;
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
        // Cloned out of the table: resolving looks the host's name up.
        let candidate = self
            .candidates
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(candidate_id)
            .map_err(no_longer_listed)?
            .candidate
            .clone();
        if let Candidate::Unsupported { reason } = candidate {
            return Err(StremioError::new("stream_unsupported", in_words(reason)));
        }
        resolve(&candidate)
    }

    // ---- account -------------------------------------------------------------------------------------------

    pub fn account_status(&self) -> Value {
        match self.account.current() {
            Some(account) => account_view(&account),
            None => json!({ "signedIn": false }),
        }
    }

    /// Sign in with email and password. The password is sent to the Stremio API once and never stored; the
    /// session key is kept in the OS credential store. Then the add-on collection is adopted from the account.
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
        let account = self.account.sign_in(|| {
            let result: APIResult<AuthResponse> =
                block_on(fetch_api::<DesktopEnv, _, _, _>(&request)).map_err(request_failed)?;
            let auth = result
                .into_result()
                .map_err(|e| StremioError::new("sign_in_refused", e.message))?;
            Ok(Account::new(auth.key.0, auth.user.email))
        })?;
        // The account's add-ons replace the local list when it has any. A failed pull leaves sign-in in place and is
        // reported as `addonSyncError` so the app can say why the list did not change.
        let mut signed_in = account_view(&account);
        if let Err(e) = self.pull_addons(&account) {
            signed_in["addonSyncError"] = Value::String(e.to_string());
        }
        Ok(signed_in)
    }

    pub fn logout(&self) -> Result<Value> {
        let account = self.account.current();
        let mut out = json!({ "signedIn": false });
        if let Some(account) = account {
            let request = APIRequest::Logout {
                auth_key: AuthKey(account.auth_key().to_owned()),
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
        self.account.sign_out()?;
        store_set::<Vec<Value>>(LIBRARY_KEY, None)?;
        Ok(out)
    }

    fn pull_addons(&self, account: &Account) -> Result<()> {
        let request = APIRequest::AddonCollectionGet {
            auth_key: AuthKey(account.auth_key().to_owned()),
            update: true,
        };
        let result: APIResult<CollectionResponse> =
            block_on(fetch_api::<DesktopEnv, _, _, _>(&request)).map_err(request_failed)?;
        let collection = result
            .into_result()
            .map_err(|e| StremioError::new("sync_failed", e.message))?;
        let adopted = adoptable(collection.addons, ADDONS_ADOPTED, |d| &mut d.transport_url);
        if adopted.is_empty() {
            return Ok(());
        }
        let mut addons = self.addons.lock().unwrap_or_else(|p| p.into_inner());
        *addons = adopted;
        store_set(ADDONS_KEY, Some(&*addons))
    }

    /// `{ items: LibraryItem[] }`: the account's library, fetched when signed in, else the last copy (empty when
    /// signed out). Removed and temporary items are left out.
    pub fn library(&self) -> Result<Value> {
        let Some(account) = self.account.current() else {
            return Ok(json!({ "items": [] }));
        };
        let request = DatastoreRequest {
            auth_key: AuthKey(account.auth_key().to_owned()),
            collection: "libraryItem".to_owned(),
            command: DatastoreCommand::Get {
                ids: vec![],
                all: true,
            },
        };
        let fetched: std::result::Result<APIResult<LibraryItemsResponse>, EnvError> =
            block_on(fetch_api::<DesktopEnv, _, _, _>(&request));
        let items: Vec<Value> = match fetched.map_err(request_failed).and_then(|r| {
            r.into_result()
                .map_err(|e| StremioError::new("sync_failed", e.message))
        }) {
            Ok(LibraryItemsResponse(items)) => {
                let views: Vec<Value> = items
                    .iter()
                    .filter(|i| !i.removed && !i.temp)
                    .map(library_view)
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
    fn meta_cache_evicts_oldest_entries_above_cap() {
        let mut cache = MetaCache::default();
        let url = Url::parse("https://v3-cinemeta.strem.io/manifest.json").unwrap();
        for i in 0..5 {
            let item: MetaItem = serde_json::from_value(json!({
                "id": format!("tt{i}"),
                "type": "movie",
                "name": format!("Title {i}")
            }))
            .unwrap();
            cache.insert(format!("tt{i}"), (item, url.clone()), 3);
        }
        assert!(!cache.contains_key("tt0"));
        assert!(!cache.contains_key("tt1"));
        assert!(cache.contains_key("tt2"));
        assert!(cache.contains_key("tt3"));
        assert!(cache.contains_key("tt4"));
    }

    // rk-test: contract
    #[test]
    fn every_reason_a_stream_is_not_played_is_worded() {
        for (raw, words) in [
            (
                json!({ "url": "http://192.168.1.2/a.mkv" }),
                "private networks",
            ),
            (json!({ "url": "file:///etc/passwd" }), "kind of link"),
            (json!({ "infoHash": "xyz" }), "hash"),
            (json!({ "ytId": "a&b=c" }), "YouTube"),
            (json!({ "externalUrl": "javascript:alert(1)" }), "https"),
            (json!({ "rarUrls": [] }), "RAR"),
            (json!({ "nzbUrl": "x" }), "Usenet"),
        ] {
            let Candidate::Unsupported { reason } = classify_stream(&raw) else {
                panic!("{raw} would be played");
            };
            assert!(in_words(reason).contains(words), "{raw}: {reason}");
        }
    }
}
