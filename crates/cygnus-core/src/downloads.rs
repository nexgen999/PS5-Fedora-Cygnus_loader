//! Gestionnaire de téléchargements.
//!
//! - file d'attente avec limite de téléchargements simultanés ;
//! - pause, reprise (HTTP Range), annulation, nouvelle tentative ;
//! - téléchargement segmenté quand l'hôte l'accepte ;
//! - reprise après coupure : les fichiers `.part` et la file sont conservés ;
//! - historique sauvegardé sur disque (jeu, lien, date, taille, dossier, état) ;
//! - événements de progression pour l'interface (vitesse, courbe, temps restant).

use crate::hosts::registry::HostRegistry;
use crate::hosts::{HostError, HostPlugin, RangeSpec, Verification, DEFAULT_CONNECT_TIMEOUT};
use crate::models::is_http_url;
use chrono::Utc;
use futures_util::stream::FuturesUnordered;
use futures_util::StreamExt;
use percent_encoding::percent_decode_str;
use reqwest::header::CONTENT_LENGTH;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use url::Url;
use uuid::Uuid;

pub const SEGMENT_COUNT: u32 = 4;
const MAX_HISTORY: usize = 500;

pub type EventCallback = Arc<dyn Fn(DownloadEvent) + Send + Sync>;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DownloadStatus {
    Queued,
    Running,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct EnqueueRequest {
    pub url: String,
    /// Nom lisible souhaité (ex. titre du jeu). Sert à fabriquer un nom de fichier propre.
    pub name: Option<String>,
    /// Titre du jeu ou de l'entrée, conservé dans l'historique.
    pub title: Option<String>,
    pub source_id: Option<String>,
    /// Dossier de destination propre à cet élément (sinon le dossier par défaut).
    pub dest_dir: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct DownloadItem {
    pub id: String,
    pub url: String,
    pub name: String,
    /// Chemin complet du fichier final.
    pub dest: String,
    pub dest_dir: String,
    pub title: Option<String>,
    pub source_id: Option<String>,
    pub host_id: String,
    pub host_name: String,
    pub status: DownloadStatus,
    pub received: u64,
    pub total: Option<u64>,
    pub speed_bps: f64,
    pub eta_secs: Option<u64>,
    pub error: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub segment_count: Option<u32>,
    pub retry_count: u32,
}

impl Default for DownloadStatus {
    fn default() -> Self {
        DownloadStatus::Queued
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub download_id: String,
    pub title: String,
    pub name: String,
    pub url: String,
    pub dest: String,
    pub folder: String,
    pub size: u64,
    pub date: String,
    pub status: String,
    pub host: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct DownloadEvent {
    pub items: Vec<DownloadItem>,
    pub aggregate_speed_bps: f64,
    pub max_concurrent: usize,
    pub segmented: bool,
    pub active_count: usize,
    pub queued_count: usize,
    pub completed_count: usize,
    pub dest_dir: String,
}

#[derive(Clone)]
pub struct ManagerConfig {
    pub dest_dir: PathBuf,
    pub state_dir: PathBuf,
    pub max_concurrent: usize,
    pub segmented: bool,
    /// Taille minimale pour tenter le segmenté (4 segments).
    pub segmented_threshold: u64,
    /// Nombre de reprises automatiques sur erreur réseau temporaire.
    pub auto_retries: u32,
    pub tick_ms: u64,
    pub registry: Option<Arc<HostRegistry>>,
    pub on_event: Option<EventCallback>,
}

impl ManagerConfig {
    pub fn new(dest_dir: impl AsRef<Path>, state_dir: impl AsRef<Path>) -> Self {
        Self {
            dest_dir: dest_dir.as_ref().to_path_buf(),
            state_dir: state_dir.as_ref().to_path_buf(),
            max_concurrent: 2,
            segmented: true,
            segmented_threshold: 8 * 1024 * 1024,
            auto_retries: 2,
            tick_ms: 200,
            registry: None,
            on_event: None,
        }
    }
    pub fn with_max_concurrent(mut self, n: usize) -> Self {
        self.max_concurrent = n;
        self
    }
    pub fn with_segmented(mut self, enabled: bool) -> Self {
        self.segmented = enabled;
        self
    }
    pub fn with_threshold(mut self, bytes: u64) -> Self {
        self.segmented_threshold = bytes;
        self
    }
    pub fn with_auto_retries(mut self, n: u32) -> Self {
        self.auto_retries = n;
        self
    }
    pub fn with_tick_ms(mut self, ms: u64) -> Self {
        self.tick_ms = ms.max(20);
        self
    }
    pub fn with_registry(mut self, registry: Arc<HostRegistry>) -> Self {
        self.registry = Some(registry);
        self
    }
    pub fn with_on_event(mut self, callback: EventCallback) -> Self {
        self.on_event = Some(callback);
        self
    }
}

#[derive(Serialize, Deserialize, Default)]
struct QueueFile {
    #[serde(default)]
    items: Vec<DownloadItem>,
}

struct State {
    items: Vec<DownloadItem>,
    history: Vec<HistoryEntry>,
    tokens: HashMap<String, CancellationToken>,
    max_concurrent: usize,
    segmented: bool,
    dest_dir: PathBuf,
    aggregate_speed_bps: f64,
    last_sample_instant: Instant,
    last_sample_bytes: u64,
    item_samples: HashMap<String, (u64, Instant)>,
    tick_counter: u64,
}

struct Inner {
    client: reqwest::Client,
    registry: Arc<HostRegistry>,
    state_dir: PathBuf,
    queue_path: PathBuf,
    history_path: PathBuf,
    tick_ms: u64,
    segmented_threshold: u64,
    auto_retries: u32,
    on_event: Option<EventCallback>,
    state: Mutex<State>,
    notify: Notify,
    shutting_down: AtomicBool,
}

#[derive(Clone)]
pub struct DownloadManager {
    inner: Arc<Inner>,
}

impl DownloadManager {
    /// Crée le gestionnaire, recharge la file et l'historique depuis le disque.
    pub fn new(config: ManagerConfig) -> Self {
        let _ = fs::create_dir_all(&config.dest_dir);
        let _ = fs::create_dir_all(&config.state_dir);
        let queue_path = config.state_dir.join("queue.json");
        let history_path = config.state_dir.join("history.json");

        let mut items: Vec<DownloadItem> = fs::read_to_string(&queue_path)
            .ok()
            .and_then(|text| serde_json::from_str::<QueueFile>(&text).ok())
            .map(|q| q.items)
            .unwrap_or_default();
        // Après une coupure, les téléchargements interrompus repartent en file.
        for item in &mut items {
            if item.status == DownloadStatus::Running {
                item.status = DownloadStatus::Queued;
            }
            item.speed_bps = 0.0;
            item.eta_secs = None;
            if item.dest_dir.trim().is_empty() {
                item.dest_dir = config.dest_dir.to_string_lossy().to_string();
            }
        }
        let history: Vec<HistoryEntry> = fs::read_to_string(&history_path)
            .ok()
            .and_then(|text| serde_json::from_str::<Vec<HistoryEntry>>(&text).ok())
            .unwrap_or_default();

        let client = reqwest::Client::builder()
            .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
            .redirect(reqwest::redirect::Policy::limited(10))
            .user_agent(crate::hosts::DEFAULT_USER_AGENT)
            .build()
            .unwrap_or_default();

        let now = Instant::now();
        let inner = Arc::new(Inner {
            client,
            registry: config
                .registry
                .unwrap_or_else(|| Arc::new(HostRegistry::with_defaults())),
            state_dir: config.state_dir.clone(),
            queue_path,
            history_path,
            tick_ms: config.tick_ms.max(20),
            segmented_threshold: config.segmented_threshold,
            auto_retries: config.auto_retries,
            on_event: config.on_event,
            state: Mutex::new(State {
                items,
                history,
                tokens: HashMap::new(),
                max_concurrent: config.max_concurrent.clamp(1, 6),
                segmented: config.segmented,
                dest_dir: config.dest_dir.clone(),
                aggregate_speed_bps: 0.0,
                last_sample_instant: now,
                last_sample_bytes: 0,
                item_samples: HashMap::new(),
                tick_counter: 0,
            }),
            notify: Notify::new(),
            shutting_down: AtomicBool::new(false),
        });
        let manager = Self { inner };
        persist_queue(&manager.inner);
        manager
    }

    /// Démarre la boucle de planification dans le runtime Tokio courant.
    pub fn start(&self) {
        let manager = self.clone();
        tokio::spawn(async move { manager.run_loop().await });
    }

    /// Variante pour les runtimes gérés par l'application (Tauri).
    pub async fn run_loop(self) {
        let inner = self.inner.clone();
        let mut interval = tokio::time::interval(Duration::from_millis(inner.tick_ms));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            if inner.shutting_down.load(Ordering::SeqCst) {
                break;
            }
            tokio::select! {
                _ = inner.notify.notified() => {}
                _ = interval.tick() => {}
            }
            if inner.shutting_down.load(Ordering::SeqCst) {
                break;
            }
            start_queued(&inner);
            tick(&inner);
        }
    }

    /// Arrête la boucle : les téléchargements en cours sont mis en pause.
    pub fn shutdown(&self) {
        self.inner.shutting_down.store(true, Ordering::SeqCst);
        {
            let mut st = lock_state(&self.inner);
            let ids: Vec<String> = st
                .items
                .iter()
                .filter(|i| i.status == DownloadStatus::Running)
                .map(|i| i.id.clone())
                .collect();
            for id in ids {
                if let Some(tok) = st.tokens.get(&id) {
                    tok.cancel();
                }
                if let Some(item) = st.items.iter_mut().find(|i| i.id == id) {
                    if item.status == DownloadStatus::Running {
                        item.status = DownloadStatus::Paused;
                    }
                    item.speed_bps = 0.0;
                    item.eta_secs = None;
                }
            }
        }
        persist_queue(&self.inner);
        self.inner.notify.notify_waiters();
    }

    pub fn snapshot(&self) -> DownloadEvent {
        let st = lock_state(&self.inner);
        snapshot_locked(&st)
    }

    pub fn list(&self) -> Vec<DownloadItem> {
        lock_state(&self.inner).items.clone()
    }

    pub fn get(&self, id: &str) -> Option<DownloadItem> {
        lock_state(&self.inner).items.iter().find(|i| i.id == id).cloned()
    }

    pub fn history(&self) -> Vec<HistoryEntry> {
        lock_state(&self.inner).history.clone()
    }

    pub fn clear_history(&self) {
        {
            let mut st = lock_state(&self.inner);
            st.history.clear();
        }
        persist_history(&self.inner);
    }

    /// Modifie la limite de simultanéité et le mode segmenté.
    pub fn set_options(&self, max_concurrent: Option<usize>, segmented: Option<bool>) -> DownloadEvent {
        {
            let mut st = lock_state(&self.inner);
            if let Some(n) = max_concurrent {
                st.max_concurrent = n.clamp(1, 6);
            }
            if let Some(s) = segmented {
                st.segmented = s;
            }
        }
        self.inner.notify.notify_waiters();
        self.snapshot()
    }

    /// Ajoute un téléchargement (lien du catalogue ou URL collée).
    pub fn enqueue(&self, request: EnqueueRequest) -> Result<DownloadItem, String> {
        let url_raw = request.url.trim().to_string();
        if !is_http_url(&url_raw) {
            return Err("Adresse http:// ou https:// attendue.".to_string());
        }
        let url = Url::parse(&url_raw).map_err(|e| format!("Adresse invalide : {e}"))?;
        let plugin = self.inner.registry.resolve(&url);

        let (dest_dir, reserved) = {
            let st = lock_state(&self.inner);
            let custom = request
                .dest_dir
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from);
            let dest_dir = custom.unwrap_or_else(|| st.dest_dir.clone());
            let reserved: HashSet<PathBuf> = st
                .items
                .iter()
                .filter(|i| i.status != DownloadStatus::Cancelled)
                .map(|i| PathBuf::from(&i.dest))
                .collect();
            (dest_dir, reserved)
        };
        fs::create_dir_all(&dest_dir)
            .map_err(|e| format!("Impossible de créer le dossier de destination : {e}"))?;

        let hint = request
            .name
            .as_deref()
            .or(request.title.as_deref());
        let name = clean_filename(&url, hint);
        let dest = unique_dest(&dest_dir, &name, &reserved);
        let file_name = dest
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or(name);

        let item = DownloadItem {
            id: Uuid::new_v4().to_string(),
            url: url_raw,
            name: file_name,
            dest: dest.to_string_lossy().to_string(),
            dest_dir: dest_dir.to_string_lossy().to_string(),
            title: request.title.clone().filter(|s| !s.trim().is_empty()),
            source_id: request.source_id.clone().filter(|s| !s.trim().is_empty()),
            host_id: plugin.id().to_string(),
            host_name: plugin.display_name().to_string(),
            status: DownloadStatus::Queued,
            received: 0,
            total: None,
            speed_bps: 0.0,
            eta_secs: None,
            error: None,
            created_at: Utc::now().to_rfc3339(),
            completed_at: None,
            segment_count: None,
            retry_count: 0,
        };
        {
            let mut st = lock_state(&self.inner);
            st.items.push(item.clone());
        }
        self.inner.shutting_down.store(false, Ordering::SeqCst);
        persist_queue(&self.inner);
        emit(&self.inner);
        self.inner.notify.notify_waiters();
        Ok(item)
    }

    /// Ajoute plusieurs téléchargements en une fois (« Tout télécharger »).
    pub fn enqueue_many(&self, requests: Vec<EnqueueRequest>) -> Result<Vec<DownloadItem>, String> {
        let mut out = Vec::new();
        for request in requests {
            out.push(self.enqueue(request)?);
        }
        Ok(out)
    }

    /// Met en pause un élément en file ou en cours. Les fichiers `.part` restent.
    pub fn pause(&self, id: &str) -> bool {
        let changed = {
            let mut st = lock_state(&self.inner);
            let Some(pos) = st.items.iter().position(|i| i.id == id) else {
                return false;
            };
            match st.items[pos].status {
                DownloadStatus::Queued => {
                    st.items[pos].status = DownloadStatus::Paused;
                    st.items[pos].speed_bps = 0.0;
                    st.items[pos].eta_secs = None;
                    true
                }
                DownloadStatus::Running => {
                    st.items[pos].status = DownloadStatus::Paused;
                    st.items[pos].speed_bps = 0.0;
                    st.items[pos].eta_secs = None;
                    if let Some(tok) = st.tokens.get(id) {
                        tok.cancel();
                    }
                    true
                }
                _ => false,
            }
        };
        if changed {
            persist_queue(&self.inner);
            emit(&self.inner);
            self.inner.notify.notify_waiters();
        }
        changed
    }

    /// Remet en file un élément en pause, en échec ou annulé.
    pub fn resume(&self, id: &str) -> bool {
        let changed = {
            let mut st = lock_state(&self.inner);
            if st.tokens.contains_key(id) {
                return false; // l'ancienne tâche n'a pas encore rendu la main
            }
            let Some(pos) = st.items.iter().position(|i| i.id == id) else {
                return false;
            };
            match st.items[pos].status {
                DownloadStatus::Paused | DownloadStatus::Failed | DownloadStatus::Cancelled => {
                    st.items[pos].status = DownloadStatus::Queued;
                    st.items[pos].error = None;
                    st.items[pos].speed_bps = 0.0;
                    st.items[pos].eta_secs = None;
                    st.items[pos].completed_at = None;
                    true
                }
                _ => false,
            }
        };
        if changed {
            self.inner.shutting_down.store(false, Ordering::SeqCst);
            persist_queue(&self.inner);
            emit(&self.inner);
            self.inner.notify.notify_waiters();
        }
        changed
    }

    /// Nouvelle tentative après un échec ou une annulation.
    pub fn retry(&self, id: &str) -> bool {
        self.resume(id)
    }

    /// Annule un téléchargement. Les fichiers partiels sont supprimés.
    pub fn cancel(&self, id: &str) -> bool {
        let mut history: Option<HistoryEntry> = None;
        let mut changed = false;
        let mut has_pending_task = false;
        {
            let mut st = lock_state(&self.inner);
            let Some(pos) = st.items.iter().position(|i| i.id == id) else {
                return false;
            };
            match st.items[pos].status {
                DownloadStatus::Running => {
                    st.items[pos].status = DownloadStatus::Cancelled;
                    st.items[pos].speed_bps = 0.0;
                    st.items[pos].eta_secs = None;
                    if let Some(tok) = st.tokens.get(id) {
                        tok.cancel();
                    }
                    has_pending_task = true;
                    changed = true;
                }
                DownloadStatus::Queued => {
                    st.items[pos].status = DownloadStatus::Cancelled;
                    st.items[pos].received = 0;
                    st.items[pos].speed_bps = 0.0;
                    st.items[pos].eta_secs = None;
                    st.items[pos].completed_at = Some(Utc::now().to_rfc3339());
                    let _ = st.tokens.remove(id);
                    history = Some(make_history(&st.items[pos], "cancelled"));
                    changed = true;
                }
                DownloadStatus::Paused => {
                    st.items[pos].status = DownloadStatus::Cancelled;
                    st.items[pos].received = 0;
                    st.items[pos].speed_bps = 0.0;
                    st.items[pos].eta_secs = None;
                    st.items[pos].completed_at = Some(Utc::now().to_rfc3339());
                    if let Some(tok) = st.tokens.get(id) {
                        tok.cancel();
                        has_pending_task = true;
                    } else {
                        history = Some(make_history(&st.items[pos], "cancelled"));
                    }
                    changed = true;
                }
                _ => return false,
            }
        }
        if !has_pending_task {
            if let Some(item) = self.get(id) {
                cleanup_parts(Path::new(&item.dest));
            }
        }
        if changed {
            if let Some(entry) = history {
                push_history(&self.inner, entry);
            }
            persist_queue(&self.inner);
            emit(&self.inner);
            self.inner.notify.notify_waiters();
        }
        changed
    }

    /// Retire un élément de la liste. Un élément en cours doit d'abord être annulé.
    /// Le fichier final terminé n'est jamais supprimé.
    pub fn remove(&self, id: &str) -> bool {
        let removed = {
            let mut st = lock_state(&self.inner);
            if st.tokens.contains_key(id) {
                return false;
            }
            let Some(pos) = st.items.iter().position(|i| i.id == id) else {
                return false;
            };
            if st.items[pos].status == DownloadStatus::Running {
                return false;
            }
            let item = st.items.remove(pos);
            if item.status != DownloadStatus::Completed {
                cleanup_parts(Path::new(&item.dest));
            }
            true
        };
        if removed {
            persist_queue(&self.inner);
            emit(&self.inner);
            self.inner.notify.notify_waiters();
        }
        removed
    }

    /// Retire les téléchargements terminés de la liste active (l'historique reste).
    pub fn clear_completed(&self) -> usize {
        let removed = {
            let mut st = lock_state(&self.inner);
            let before = st.items.len();
            st.items.retain(|i| i.status != DownloadStatus::Completed);
            before - st.items.len()
        };
        if removed > 0 {
            persist_queue(&self.inner);
            emit(&self.inner);
        }
        removed
    }
}

fn lock_state(inner: &Inner) -> std::sync::MutexGuard<'_, State> {
    inner.state.lock().unwrap_or_else(|p| p.into_inner())
}

fn is_active(status: DownloadStatus) -> bool {
    matches!(status, DownloadStatus::Queued | DownloadStatus::Running)
}

fn snapshot_locked(st: &State) -> DownloadEvent {
    DownloadEvent {
        items: st.items.clone(),
        aggregate_speed_bps: if st.active_speed_guard() { st.aggregate_speed_bps } else { 0.0 },
        max_concurrent: st.max_concurrent,
        segmented: st.segmented,
        active_count: st.items.iter().filter(|i| i.status == DownloadStatus::Running).count(),
        queued_count: st.items.iter().filter(|i| i.status == DownloadStatus::Queued).count(),
        completed_count: st.items.iter().filter(|i| i.status == DownloadStatus::Completed).count(),
        dest_dir: st.dest_dir.to_string_lossy().to_string(),
    }
}

impl State {
    fn active_speed_guard(&self) -> bool {
        self.items.iter().any(|i| i.status == DownloadStatus::Running)
    }
}

fn emit(inner: &Arc<Inner>) {
    let (event, callback) = {
        let st = lock_state(inner);
        (snapshot_locked(&st), inner.on_event.clone())
    };
    if let Some(cb) = callback {
        cb(event);
    }
}

fn persist_queue(inner: &Arc<Inner>) {
    let items = { lock_state(inner).items.clone() };
    let data = match serde_json::to_vec_pretty(&QueueFile { items }) {
        Ok(d) => d,
        Err(_) => return,
    };
    write_atomic(&inner.queue_path, &data);
}

fn persist_history(inner: &Arc<Inner>) {
    let data = {
        let st = lock_state(inner);
        match serde_json::to_vec_pretty(&st.history) {
            Ok(d) => d,
            Err(_) => return,
        }
    };
    write_atomic(&inner.history_path, &data);
}

fn write_atomic(path: &Path, data: &[u8]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    if fs::write(&tmp, data).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

fn make_history(item: &DownloadItem, status: &str) -> HistoryEntry {
    HistoryEntry {
        id: Uuid::new_v4().to_string(),
        download_id: item.id.clone(),
        title: item
            .title
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| item.name.clone()),
        name: item.name.clone(),
        url: item.url.clone(),
        dest: item.dest.clone(),
        folder: item.dest_dir.clone(),
        size: if status == "completed" {
            item.total.unwrap_or(item.received)
        } else {
            item.received
        },
        date: Utc::now().to_rfc3339(),
        status: status.to_string(),
        host: if item.host_name.trim().is_empty() {
            item.host_id.clone()
        } else {
            item.host_name.clone()
        },
        error: item.error.clone(),
    }
}

fn push_history(inner: &Arc<Inner>, entry: HistoryEntry) {
    {
        let mut st = lock_state(inner);
        st.history.insert(0, entry);
        st.history.truncate(MAX_HISTORY);
    }
    persist_history(inner);
}

// ------------------------------------------------------------------ boucle

fn start_queued(inner: &Arc<Inner>) {
    let jobs: Vec<String> = {
        let mut st = lock_state(inner);
        let running = st
            .items
            .iter()
            .filter(|i| i.status == DownloadStatus::Running)
            .count();
        let slots = st.max_concurrent.saturating_sub(running);
        if slots == 0 {
            return;
        }
        let ids: Vec<String> = st
            .items
            .iter()
            .filter(|i| i.status == DownloadStatus::Queued && !st.tokens.contains_key(&i.id))
            .take(slots)
            .map(|i| i.id.clone())
            .collect();
        for id in &ids {
            let token = CancellationToken::new();
            st.tokens.insert(id.clone(), token);
            if let Some(item) = st.items.iter_mut().find(|i| &i.id == id) {
                item.status = DownloadStatus::Running;
                item.error = None;
                item.speed_bps = 0.0;
                item.eta_secs = None;
                item.completed_at = None;
            }
        }
        ids
    };
    for id in jobs {
        let inner2 = inner.clone();
        tokio::spawn(async move {
            run_download(inner2, id).await;
        });
    }
}

fn tick(inner: &Arc<Inner>) {
    let (event, callback, should_persist) = {
        let mut st = lock_state(inner);
        let now = Instant::now();
        let active_ids: HashSet<String> = st
            .items
            .iter()
            .filter(|i| i.status == DownloadStatus::Running)
            .map(|i| i.id.clone())
            .collect();
        let mut total_active = 0u64;
        let mut aggregate = 0.0f64;
        let State {
            items,
            item_samples,
            ..
        } = &mut *st;
        for item in items
            .iter_mut()
            .filter(|i| i.status == DownloadStatus::Running)
        {
            total_active = total_active.saturating_add(item.received);
            let (prev_bytes, prev_time) = item_samples
                .get(&item.id)
                .copied()
                .unwrap_or((item.received, now));
            let dt = now.duration_since(prev_time).as_secs_f64();
            let delta = item.received.saturating_sub(prev_bytes) as f64;
            if dt > 0.05 {
                let instant = delta / dt;
                item.speed_bps = if item.speed_bps <= 0.0 {
                    instant
                } else {
                    item.speed_bps * 0.55 + instant * 0.45
                };
                if item.speed_bps < 1.0 {
                    item.speed_bps = 0.0;
                }
            }
            item.eta_secs = item
                .total
                .filter(|t| *t > item.received && item.speed_bps > 1.0)
                .map(|t| (((t - item.received) as f64) / item.speed_bps).ceil() as u64);
            aggregate += item.speed_bps;
            item_samples.insert(item.id.clone(), (item.received, now));
        }
        item_samples.retain(|id, _| active_ids.contains(id));
        st.aggregate_speed_bps = if active_ids.is_empty() { 0.0 } else { aggregate };
        st.last_sample_instant = now;
        st.last_sample_bytes = total_active;
        st.tick_counter = st.tick_counter.wrapping_add(1);
        let should_persist = !active_ids.is_empty() && st.tick_counter % 5 == 0;
        let event = snapshot_locked(&st);
        (event, inner.on_event.clone(), should_persist)
    };
    if let Some(cb) = callback {
        cb(event);
    }
    if should_persist {
        persist_queue(inner);
    }
}

// ------------------------------------------------------------- exécution

struct DownloadOutcome {
    dest: PathBuf,
    size: u64,
}

#[derive(Debug)]
struct DlError {
    message: String,
    transient: bool,
}

impl DlError {
    fn cancelled() -> Self {
        Self {
            message: "annulé".to_string(),
            transient: false,
        }
    }
    fn permanent(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            transient: false,
        }
    }
    fn transient(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            transient: true,
        }
    }
    fn from_host(plugin: &Arc<dyn HostPlugin>, err: &HostError) -> Self {
        let transient = err.is_transient();
        let message = match err {
            HostError::Http { status, .. } => plugin.explain_error(Some(*status), &err.to_string()),
            HostError::Network(detail) => plugin.explain_error(None, detail),
            other => other.to_string(),
        };
        Self { message, transient }
    }
}

async fn run_download(inner: Arc<Inner>, id: String) {
    let token = {
        let st = lock_state(&inner);
        st.tokens.get(&id).cloned()
    };
    let Some(token) = token else {
        return;
    };
    let mut auto_attempt = 0u32;
    loop {
        if token.is_cancelled() {
            finish_stopped(&inner, &id);
            return;
        }
        match execute_download(&inner, &id, &token).await {
            Ok(outcome) => {
                finish_success(&inner, &id, outcome);
                return;
            }
            Err(err) => {
                if token.is_cancelled() {
                    finish_stopped(&inner, &id);
                    return;
                }
                if err.transient && auto_attempt < inner.auto_retries {
                    auto_attempt += 1;
                    {
                        let mut st = lock_state(&inner);
                        if let Some(item) = st.items.iter_mut().find(|i| i.id == id) {
                            item.retry_count = item.retry_count.saturating_add(1);
                            item.error = Some(format!(
                                "{} Nouvelle tentative ({}/{})…",
                                err.message, auto_attempt, inner.auto_retries
                            ));
                        }
                    }
                    emit(&inner);
                    let delay = Duration::from_millis(700 * auto_attempt as u64);
                    tokio::select! {
                        _ = token.cancelled() => {
                            finish_stopped(&inner, &id);
                            return;
                        }
                        _ = tokio::time::sleep(delay) => {}
                    }
                    continue;
                }
                finish_failed(&inner, &id, &err.message);
                return;
            }
        }
    }
}

fn finish_success(inner: &Arc<Inner>, id: &str, outcome: DownloadOutcome) {
    let mut status_after = DownloadStatus::Completed;
    {
        let mut st = lock_state(inner);
        let Some(pos) = st.items.iter().position(|i| i.id == id) else {
            st.tokens.remove(id);
            return;
        };
        if st.items[pos].status != DownloadStatus::Running {
            status_after = st.items[pos].status;
            st.tokens.remove(id);
            let _ = &status_after;
        } else {
            let item = &mut st.items[pos];
            item.status = DownloadStatus::Completed;
            item.dest = outcome.dest.to_string_lossy().to_string();
            if let Some(name) = outcome.dest.file_name() {
                item.name = name.to_string_lossy().to_string();
            }
            if let Some(parent) = outcome.dest.parent() {
                item.dest_dir = parent.to_string_lossy().to_string();
            }
            item.received = outcome.size;
            item.total = Some(outcome.size);
            item.speed_bps = 0.0;
            item.eta_secs = None;
            item.error = None;
            item.completed_at = Some(Utc::now().to_rfc3339());
            let entry = make_history(item, "completed");
            st.tokens.remove(id);
            st.item_samples.remove(id);
            st.history.insert(0, entry);
            st.history.truncate(MAX_HISTORY);
        }
    }
    if status_after != DownloadStatus::Completed {
        // Cas rare : annulation pendant l'écriture finale.
        if let Some(item) = {
            let st = lock_state(inner);
            st.items.iter().find(|i| i.id == id).cloned()
        } {
            if status_after == DownloadStatus::Cancelled {
                let _ = fs::remove_file(&outcome.dest);
                cleanup_parts(Path::new(&item.dest));
            }
        }
    }
    persist_queue(inner);
    persist_history(inner);
    emit(inner);
    inner.notify.notify_waiters();
}

fn finish_failed(inner: &Arc<Inner>, id: &str, message: &str) {
    {
        let mut st = lock_state(inner);
        let Some(pos) = st.items.iter().position(|i| i.id == id) else {
            st.tokens.remove(id);
            return;
        };
        if st.items[pos].status != DownloadStatus::Running {
            st.tokens.remove(id);
            st.item_samples.remove(id);
            return;
        }
        let item = &mut st.items[pos];
        item.status = DownloadStatus::Failed;
        item.error = Some(message.to_string());
        item.speed_bps = 0.0;
        item.eta_secs = None;
        item.completed_at = Some(Utc::now().to_rfc3339());
        let entry = make_history(item, "failed");
        st.tokens.remove(id);
        st.item_samples.remove(id);
        st.history.insert(0, entry);
        st.history.truncate(MAX_HISTORY);
    }
    persist_queue(inner);
    persist_history(inner);
    emit(inner);
    inner.notify.notify_waiters();
}

fn finish_stopped(inner: &Arc<Inner>, id: &str) {
    let mut cancelled_now = false;
    let mut dest_to_clean: Option<String> = None;
    {
        let mut st = lock_state(inner);
        let Some(pos) = st.items.iter().position(|i| i.id == id) else {
            st.tokens.remove(id);
            st.item_samples.remove(id);
            return;
        };
        st.tokens.remove(id);
        st.item_samples.remove(id);
        match st.items[pos].status {
            DownloadStatus::Cancelled => {
                st.items[pos].received = 0;
                st.items[pos].speed_bps = 0.0;
                st.items[pos].eta_secs = None;
                if st.items[pos].completed_at.is_none() {
                    st.items[pos].completed_at = Some(Utc::now().to_rfc3339());
                }
                let entry = make_history(&st.items[pos], "cancelled");
                st.history.insert(0, entry);
                st.history.truncate(MAX_HISTORY);
                dest_to_clean = Some(st.items[pos].dest.clone());
                cancelled_now = true;
            }
            DownloadStatus::Running => {
                // Arrêt sans pause explicite : on met en pause pour conserver `.part`.
                st.items[pos].status = DownloadStatus::Paused;
                st.items[pos].speed_bps = 0.0;
                st.items[pos].eta_secs = None;
            }
            _ => {
                st.items[pos].speed_bps = 0.0;
                st.items[pos].eta_secs = None;
            }
        }
    }
    if cancelled_now {
        if let Some(dest) = dest_to_clean {
            cleanup_parts(Path::new(&dest));
        }
        persist_history(inner);
    }
    persist_queue(inner);
    emit(inner);
    inner.notify.notify_waiters();
}

async fn execute_download(
    inner: &Arc<Inner>,
    id: &str,
    token: &CancellationToken,
) -> Result<DownloadOutcome, DlError> {
    let (item, segmented_setting, threshold) = {
        let st = lock_state(inner);
        let Some(item) = st.items.iter().find(|i| i.id == id).cloned() else {
            return Err(DlError::permanent("Téléchargement introuvable."));
        };
        (item, st.segmented, inner.segmented_threshold)
    };
    let (url, plugin) = inner
        .registry
        .resolve_str(&item.url)
        .map_err(|e| DlError::permanent(e.to_string()))?;
    let dest = PathBuf::from(&item.dest);
    if let Some(parent) = dest.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            return Err(DlError::permanent(format!(
                "Impossible de créer le dossier de destination : {e}"
            )));
        }
    }

    // Sonde de l'hôte (HEAD puis repli GET) ; annulable immédiatement.
    let probe = tokio::select! {
        _ = token.cancelled() => return Err(DlError::cancelled()),
        res = plugin.probe(&inner.client, &url) => res.map_err(|e| DlError::from_host(&plugin, &e))?,
    };
    let final_url = Url::parse(&probe.final_url).unwrap_or_else(|_| url.clone());
    let mut total = probe.content_length.filter(|n| *n > 0);

    {
        let mut st = lock_state(inner);
        if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
            it.host_id = plugin.id().to_string();
            it.host_name = plugin.display_name().to_string();
            if total.is_some() {
                it.total = total;
            }
        }
    }

    // Un fichier partiel plus gros que la taille annoncée est inutilisable.
    if let Some(part) = existing_part_size(&dest) {
        if let Some(t) = total {
            if part > t {
                cleanup_parts(&dest);
            }
        }
    }
    let _part_size = file_len(&part_path(&dest, None));
    let segs_existing = segment_sizes(&dest);
    let any_segments = segs_existing.iter().any(|s| *s > 0);
    let host_segments_ok = plugin.supports_segmented(&url, &probe) && total.is_some();

    // Des segments d'une ancienne configuration (autre taille totale) sont inutilisables.
    if any_segments {
        let stale = !host_segments_ok || item.total != total;
        if stale {
            cleanup_parts(&dest);
        }
    }
    let any_segments = segment_sizes(&dest).iter().any(|s| *s > 0);
    let has_single_part = file_len(&part_path(&dest, None)) > 0;
    if has_single_part && any_segments {
        let _ = fs::remove_file(part_path(&dest, None));
    }

    let can_segment = segmented_setting
        && host_segments_ok
        && total.map(|t| t >= threshold.max(SEGMENT_COUNT as u64)).unwrap_or(false);
    let use_segmented = if any_segments {
        true
    } else if has_single_part {
        // Reprise d'un téléchargement simple déjà commencé : on reste en simple.
        false
    } else {
        can_segment
    };

    if use_segmented {
        let total = total.ok_or_else(|| DlError::permanent("Taille du fichier inconnue."))?;
        let seg_len = total.div_ceil(SEGMENT_COUNT as u64);
        let existing = segment_sizes(&dest);
        let initial: u64 = existing.iter().map(|s| (*s).min(seg_len)).sum();
        set_progress(inner, id, initial, Some(total), Some(SEGMENT_COUNT));

        let work_token = token.child_token();
        let mut futs = FuturesUnordered::new();
        for i in 0..SEGMENT_COUNT {
            let start = i as u64 * seg_len;
            if start >= total {
                break;
            }
            let end = (((i as u64 + 1) * seg_len).min(total)) - 1;
            let job = SegmentJob {
                inner: inner.clone(),
                id: id.to_string(),
                plugin: plugin.clone(),
                url: final_url.clone(),
                dest: dest.clone(),
                index: i,
                start,
                end,
                token: work_token.clone(),
            };
            futs.push(async move { download_segment(job).await });
        }
        let mut first_error: Option<DlError> = None;
        while let Some(res) = futs.next().await {
            if let Err(err) = res {
                if first_error.is_none() {
                    first_error = Some(err);
                    work_token.cancel();
                }
            }
        }
        if token.is_cancelled() {
            return Err(DlError::cancelled());
        }
        if let Some(err) = first_error {
            // Si l'erreur est due à l'annulation des autres segments, garder l'erreur initiale.
            return Err(err);
        }
        // Vérifie que chaque segment a la bonne taille avant de fusionner.
        let sizes = segment_sizes(&dest);
        for (i, expected) in segment_expected_sizes(total).into_iter().enumerate() {
            let got = sizes.get(i).copied().unwrap_or(0);
            if got != expected {
                return Err(DlError::transient(format!(
                    "Segment {} incomplet ({}/{} octets).",
                    i + 1,
                    got,
                    expected
                )));
            }
        }
        let merged = part_path(&dest, None);
        merge_segments(&dest, &merged, SEGMENT_COUNT, &work_token)
            .await
            .map_err(|e| DlError::transient(format!("Fusion des segments impossible : {e}")))?;
        set_progress(inner, id, total, Some(total), Some(SEGMENT_COUNT));
        let final_dest = unique_final_path(&dest);
        tokio::fs::rename(&merged, &final_dest)
            .await
            .map_err(|e| DlError::permanent(format!("Renommage du fichier impossible : {e}")))?;
        cleanup_segments(&dest);
        verify_and_finish(&plugin, &final_dest, total).await?;
        return Ok(DownloadOutcome {
            dest: final_dest,
            size: total,
        });
    }

    // ------------------------------------------------------------ simple
    let part = part_path(&dest, None);
    let mut existing = file_len(&part);
    if let Some(t) = total {
        if existing > t {
            let _ = fs::remove_file(&part);
            existing = 0;
        } else if existing == t && t > 0 {
            let final_dest = unique_final_path(&dest);
            let _ = fs::remove_file(&final_dest);
            tokio::fs::rename(&part, &final_dest)
                .await
                .map_err(|e| DlError::permanent(format!("Renommage du fichier impossible : {e}")))?;
            verify_and_finish(&plugin, &final_dest, existing).await?;
            set_progress(inner, id, existing, Some(existing), None);
            return Ok(DownloadOutcome {
                dest: final_dest,
                size: existing,
            });
        }
    }
    set_progress(inner, id, existing, total, None);

    let range = if existing > 0 {
        Some(RangeSpec::From(existing))
    } else {
        None
    };
    let mut resp = tokio::select! {
        _ = token.cancelled() => return Err(DlError::cancelled()),
        res = plugin
            .prepare_request(&inner.client, &final_url, reqwest::Method::GET, range)
            .send() => res.map_err(|e| DlError::from_host(&plugin, &HostError::Network(e.to_string())))?,
    };

    let status = resp.status();
    if existing > 0 && status == StatusCode::RANGE_NOT_SATISFIABLE {
        if total == Some(existing) {
            drop(resp);
            let final_dest = unique_final_path(&dest);
            let _ = fs::remove_file(&final_dest);
            tokio::fs::rename(&part, &final_dest)
                .await
                .map_err(|e| DlError::permanent(format!("Renommage du fichier impossible : {e}")))?;
            verify_and_finish(&plugin, &final_dest, existing).await?;
            return Ok(DownloadOutcome {
                dest: final_dest,
                size: existing,
            });
        }
        // Fichier partiel inutilisable : on repart de zéro à la prochaine tentative.
        let _ = fs::remove_file(&part);
        set_progress(inner, id, 0, total, None);
        return Err(DlError::transient(
            "Le serveur a refusé la reprise. Nouvelle tentative depuis zéro.",
        ));
    }
    if !status.is_success() {
        let code = status.as_u16();
        let message = plugin.explain_error(Some(code), "");
        return Err(DlError {
            message,
            transient: is_transient_status(code),
        });
    }

    let append = existing > 0 && status == StatusCode::PARTIAL_CONTENT;
    if existing > 0 && !append {
        // Le serveur ignore Range : on réécrit le fichier depuis le début.
        existing = 0;
        set_progress(inner, id, 0, total, None);
    }
    if total.is_none() {
        total = resp.content_length().filter(|n| *n > 0).map(|n| {
            if append {
                existing + n
            } else {
                n
            }
        });
        if total.is_some() {
            let mut st = lock_state(inner);
            if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
                it.total = total;
            }
        }
    }

    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(append)
        .truncate(!append)
        .open(&part)
        .await
        .map_err(|e| DlError::permanent(format!("Ouverture du fichier impossible : {e}")))?;

    let mut received = existing;
    loop {
        let chunk = tokio::select! {
            _ = token.cancelled() => {
                let _ = file.flush().await;
                return Err(DlError::cancelled());
            }
            c = resp.chunk() => c.map_err(|e| DlError::transient(format!("Connexion interrompue : {e}")))?,
        };
        let Some(chunk) = chunk else {
            break;
        };
        if chunk.is_empty() {
            continue;
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| DlError::permanent(format!("Écriture impossible : {e}")))?;
        received = received.saturating_add(chunk.len() as u64);
        add_progress(inner, id, chunk.len() as u64, total);
    }
    file.flush()
        .await
        .map_err(|e| DlError::permanent(format!("Écriture impossible : {e}")))?;
    drop(file);

    if let Some(t) = total {
        if received < t {
            return Err(DlError::transient(format!(
                "Téléchargement incomplet ({received}/{t} octets). Reprise possible."
            )));
        }
    }
    let final_dest = unique_final_path(&dest);
    tokio::fs::rename(&part, &final_dest)
        .await
        .map_err(|e| DlError::permanent(format!("Renommage du fichier impossible : {e}")))?;
    verify_and_finish(&plugin, &final_dest, received).await?;
    set_progress(inner, id, received, Some(received), None);
    Ok(DownloadOutcome {
        dest: final_dest,
        size: received,
    })
}

async fn verify_and_finish(
    plugin: &Arc<dyn HostPlugin>,
    path: &Path,
    size: u64,
) -> Result<Verification, DlError> {
    let check = plugin
        .verify(path, Some(size))
        .await
        .map_err(|e| DlError::permanent(format!("Vérification impossible : {e}")))?;
    if !check.ok {
        let _ = fs::remove_file(path);
        return Err(DlError::permanent(format!(
            "Vérification échouée : {}",
            check.message
        )));
    }
    Ok(check)
}

struct SegmentJob {
    inner: Arc<Inner>,
    id: String,
    plugin: Arc<dyn HostPlugin>,
    url: Url,
    dest: PathBuf,
    index: u32,
    start: u64,
    end: u64,
    token: CancellationToken,
}

async fn download_segment(job: SegmentJob) -> Result<(), DlError> {
    let length = job.end - job.start + 1;
    let path = part_path(&job.dest, Some(job.index));
    let mut existing = file_len(&path);
    if existing > length {
        let _ = fs::remove_file(&path);
        existing = 0;
    }
    if existing == length {
        return Ok(());
    }
    let range_start = job.start + existing;
    let range = RangeSpec::Inclusive(range_start, job.end);
    let mut resp = tokio::select! {
        _ = job.token.cancelled() => return Err(DlError::cancelled()),
        res = job
            .plugin
            .prepare_request(&job.inner.client, &job.url, reqwest::Method::GET, Some(range))
            .send() => res.map_err(|e| DlError::from_host(&job.plugin, &HostError::Network(e.to_string())))?,
    };
    let status = resp.status();
    if status == StatusCode::RANGE_NOT_SATISFIABLE {
        if existing == length {
            return Ok(());
        }
        return Err(DlError::permanent("Le serveur refuse la plage demandée pour un segment."));
    }
    if status == StatusCode::OK {
        return Err(DlError::permanent(
            "Le serveur ignore les plages HTTP : téléchargement segmenté impossible.",
        ));
    }
    if !status.is_success() {
        let code = status.as_u16();
        return Err(DlError {
            message: job.plugin.explain_error(Some(code), ""),
            transient: is_transient_status(code),
        });
    }
    if status != StatusCode::PARTIAL_CONTENT {
        return Err(DlError::permanent(format!(
            "Réponse inattendue du serveur pour un segment (HTTP {code}).",
            code = status.as_u16()
        )));
    }
    let append = existing > 0;
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(append)
        .truncate(!append)
        .open(&path)
        .await
        .map_err(|e| DlError::permanent(format!("Ouverture du segment impossible : {e}")))?;
    let mut remaining = length - existing;
    while remaining > 0 {
        let chunk = tokio::select! {
            _ = job.token.cancelled() => {
                let _ = file.flush().await;
                return Err(DlError::cancelled());
            }
            c = resp.chunk() => c.map_err(|e| DlError::transient(format!("Connexion interrompue : {e}")))?,
        };
        let Some(chunk) = chunk else {
            break;
        };
        if chunk.is_empty() {
            continue;
        }
        let take = (chunk.len() as u64).min(remaining) as usize;
        file.write_all(&chunk[..take])
            .await
            .map_err(|e| DlError::permanent(format!("Écriture du segment impossible : {e}")))?;
        remaining -= take as u64;
        add_progress(&job.inner, &job.id, take as u64, None);
    }
    file.flush()
        .await
        .map_err(|e| DlError::permanent(format!("Écriture du segment impossible : {e}")))?;
    drop(file);
    if remaining > 0 {
        return Err(DlError::transient(format!(
            "Segment {} incomplet ({} octets manquants).",
            job.index + 1,
            remaining
        )));
    }
    Ok(())
}

async fn merge_segments(
    dest: &Path,
    merged: &Path,
    count: u32,
    token: &CancellationToken,
) -> Result<(), String> {
    let mut out = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(merged)
        .await
        .map_err(|e| e.to_string())?;
    for i in 0..count {
        if token.is_cancelled() {
            return Err("annulé".to_string());
        }
        let seg = part_path(dest, Some(i));
        if !seg.is_file() {
            continue;
        }
        let mut input = tokio::fs::File::open(&seg).await.map_err(|e| e.to_string())?;
        tokio::io::copy(&mut input, &mut out).await.map_err(|e| e.to_string())?;
    }
    out.flush().await.map_err(|e| e.to_string())?;
    Ok(())
}

fn add_progress(inner: &Arc<Inner>, id: &str, delta: u64, total: Option<u64>) {
    let mut st = lock_state(inner);
    if let Some(item) = st.items.iter_mut().find(|i| i.id == id) {
        item.received = item.received.saturating_add(delta);
        if total.is_some() {
            item.total = total;
        }
    }
}

fn set_progress(
    inner: &Arc<Inner>,
    id: &str,
    received: u64,
    total: Option<u64>,
    segments: Option<u32>,
) {
    let mut st = lock_state(inner);
    if let Some(item) = st.items.iter_mut().find(|i| i.id == id) {
        item.received = received;
        if total.is_some() {
            item.total = total;
        } else {
            item.total = None;
        }
        item.segment_count = segments;
    }
}

fn is_transient_status(code: u16) -> bool {
    code == 408 || code == 425 || code == 429 || code >= 500
}

// ------------------------------------------------------------- fichiers

fn part_path(dest: &Path, segment: Option<u32>) -> PathBuf {
    let mut os: OsString = dest.as_os_str().to_os_string();
    match segment {
        Some(i) => os.push(format!(".part.{i}")),
        None => os.push(".part"),
    }
    PathBuf::from(os)
}

fn file_len(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .unwrap_or(0)
}

fn existing_part_size(dest: &Path) -> Option<u64> {
    let n = file_len(&part_path(dest, None));
    if n > 0 {
        Some(n)
    } else {
        None
    }
}

fn segment_expected_sizes(total: u64) -> Vec<u64> {
    let seg_len = total.div_ceil(SEGMENT_COUNT as u64);
    let mut out = Vec::new();
    for i in 0..SEGMENT_COUNT {
        let start = i as u64 * seg_len;
        if start >= total {
            break;
        }
        let end = (((i as u64 + 1) * seg_len).min(total)) - 1;
        out.push(end - start + 1);
    }
    out
}

fn segment_sizes(dest: &Path) -> Vec<u64> {
    (0..SEGMENT_COUNT)
        .map(|i| file_len(&part_path(dest, Some(i))))
        .collect()
}

fn cleanup_segments(dest: &Path) {
    for i in 0..SEGMENT_COUNT {
        let _ = fs::remove_file(part_path(dest, Some(i)));
    }
}

fn cleanup_parts(dest: &Path) {
    let _ = fs::remove_file(part_path(dest, None));
    cleanup_segments(dest);
}

/// Nom de fichier propre : retire les caractères interdits, garde une extension
/// simple issue de l'URL et utilise le nom lisible fourni par le catalogue.
pub fn clean_filename(url: &Url, hint: Option<&str>) -> String {
    let decoded_path = percent_decode_str(url.path()).decode_utf8_lossy().to_string();
    let url_name = decoded_path
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    let ext = Path::new(&url_name)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty() && e.len() <= 10 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(|e| e.to_ascii_lowercase());

    let hint_clean = hint.map(str::trim).filter(|s| !s.is_empty());
    let mut base = match hint_clean {
        Some(h) => h.to_string(),
        None => {
            if url_name.is_empty() {
                "fichier".to_string()
            } else {
                url_name.clone()
            }
        }
    };
    if let Some(ext) = &ext {
        let suffix = format!(".{ext}");
        if base.to_lowercase().ends_with(&suffix) {
            let cut = base.len() - suffix.len();
            base.truncate(cut);
        }
    }
    // Si le nom lisible contient déjà une extension différente de celle de l'URL,
    // on la garde telle quelle quand l'URL n'a pas d'extension.
    let mut clean = sanitize_component(&base);
    if clean.is_empty() {
        clean = "fichier".to_string();
    }
    let clean: String = clean.chars().take(120).collect();
    let clean = clean.trim().trim_matches('.').trim();
    let clean = if clean.is_empty() { "fichier" } else { clean };
    match ext {
        Some(ext) => format!("{clean}.{ext}"),
        None => clean.to_string(),
    }
}

fn sanitize_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_space = false;
    for c in input.chars() {
        let c = if c.is_control() {
            ' '
        } else if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            ' '
        } else {
            c
        };
        if c.is_whitespace() {
            if !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out.trim().trim_matches('.').trim().to_string()
}

fn unique_dest(dir: &Path, name: &str, reserved: &HashSet<PathBuf>) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() && !reserved.contains(&candidate) {
        return candidate;
    }
    let (stem, ext) = split_name(name);
    for n in 1..100_000u32 {
        let next = dir.join(format!("{stem} ({n}){ext}"));
        if !next.exists() && !reserved.contains(&next) {
            return next;
        }
    }
    dir.join(format!("{}-{}{}", stem, Uuid::new_v4(), ext))
}

fn unique_final_path(dest: &Path) -> PathBuf {
    if !dest.exists() {
        return dest.to_path_buf();
    }
    let dir = dest.parent().unwrap_or_else(|| Path::new("."));
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "fichier".to_string());
    let (stem, ext) = split_name(&name);
    for n in 1..100_000u32 {
        let next = dir.join(format!("{stem} ({n}){ext}"));
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{}-{}{}", stem, Uuid::new_v4(), ext))
}

fn split_name(name: &str) -> (String, String) {
    match name.rfind('.') {
        Some(pos) if pos > 0 && pos + 1 < name.len() => (name[..pos].to_string(), name[pos..].to_string()),
        _ => (name.to_string(), String::new()),
    }
}

// Les tests d'intégration du gestionnaire (serveur HTTP local) sont dans
// `tests/downloads_http.rs`.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_fichier_propres() {
        let u = Url::parse("https://example.org/download/PPSA05132%20sifu.ffpfsc?token=abc").unwrap();
        assert_eq!(clean_filename(&u, None), "PPSA05132 sifu.ffpfsc");
        assert_eq!(
            clean_filename(&u, Some("Sifu: Deluxe / Edition?")),
            "Sifu Deluxe Edition.ffpfsc"
        );
        let pkg = Url::parse("http://zeus.dl.playstation.net/cdn/UP0001/ABC.pkg").unwrap();
        assert_eq!(
            clean_filename(&pkg, Some("Call of Duty Classic (EU)")),
            "Call of Duty Classic (EU).pkg"
        );
        // Le nom lisible contient déjà la bonne extension.
        assert_eq!(
            clean_filename(&pkg, Some("Mon Jeu.pkg")),
            "Mon Jeu.pkg"
        );
        let no_ext = Url::parse("https://example.org/telecharger/").unwrap();
        assert_eq!(clean_filename(&no_ext, Some("Jeu sans extension")), "Jeu sans extension");
        assert_eq!(clean_filename(&no_ext, None), "fichier");
        assert!(!clean_filename(&pkg, Some("..\\..\\evil")).contains(".."));
        assert!(!clean_filename(&pkg, Some("a/b\\c:d")).contains('/'));
    }

    #[test]
    fn noms_uniques() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("jeu.pkg"), b"x").unwrap();
        let reserved = HashSet::new();
        assert_eq!(
            unique_dest(dir.path(), "jeu.pkg", &reserved).file_name().unwrap().to_string_lossy(),
            "jeu (1).pkg"
        );
        let mut r = HashSet::new();
        r.insert(dir.path().join("autre.pkg"));
        assert_eq!(
            unique_dest(dir.path(), "autre.pkg", &r).file_name().unwrap().to_string_lossy(),
            "autre (1).pkg"
        );
    }

    #[test]
    fn tailles_des_segments() {
        assert_eq!(segment_expected_sizes(100), vec![25, 25, 25, 25]);
        assert_eq!(segment_expected_sizes(101), vec![26, 26, 26, 23]);
        assert_eq!(segment_expected_sizes(3), vec![1, 1, 1]);
    }

    #[test]
    fn fichier_partiel_et_nettoyage() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("a.pkg");
        fs::write(part_path(&dest, None), b"abc").unwrap();
        fs::write(part_path(&dest, Some(0)), b"a").unwrap();
        cleanup_parts(&dest);
        assert!(!part_path(&dest, None).exists());
        assert!(!part_path(&dest, Some(0)).exists());
    }
}
