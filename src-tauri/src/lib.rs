//! Application Tauri 2 de Cygnus Loader.
//!
//! Toute la logique métier est dans `cygnus-core`. Ce fichier expose les
//! commandes à l'interface web et branche les événements de téléchargement.

use cygnus_core::downloads::EventCallback;
use cygnus_core::hosts::HostRegistry;
use cygnus_core::{
    AppStore, CacheStats, CatalogLoadResult, CatalogQuery, CatalogService, CatalogStatus,
    DownloadEvent, DownloadItem, DownloadManager, EnqueueRequest, GameEntry, HistoryEntry,
    ImageCache, ManagerConfig, QueryResult, Settings, UpdateInfo,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

struct AppState {
    store: Arc<AppStore>,
    catalog: Arc<CatalogService>,
    downloads: DownloadManager,
    images: ImageCache,
    data_dir: PathBuf,
    config_dir: PathBuf,
    default_dest_dir: PathBuf,
    plugins: Vec<cygnus_core::hosts::PluginInfo>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SystemStats {
    disk_free_bytes: u64,
    disk_total_bytes: u64,
    cache_bytes: u64,
    cache_files: u64,
    app_data_dir: String,
    default_dest_dir: String,
    catalog_cache_dir: String,
    image_cache_dir: String,
    version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    settings: Settings,
    favorites: Vec<String>,
    catalog: CatalogStatus,
    downloads: DownloadEvent,
    history: Vec<HistoryEntry>,
    system: SystemStats,
    plugins: Vec<cygnus_core::hosts::PluginInfo>,
    version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedImage {
    data_url: Option<String>,
    mime: Option<String>,
    cached: bool,
    fallback: bool,
    error: Option<String>,
}

fn app_paths() -> (PathBuf, PathBuf) {
    let data_dir = dirs_data_dir().join("cygnus-loader");
    let config_dir = dirs_config_dir().join("cygnus-loader");
    (data_dir, config_dir)
}

fn dirs_data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn dirs_config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn disk_for_path(path: &Path) -> (u64, u64) {
    let mut probe = path.to_path_buf();
    for _ in 0..12 {
        if probe.exists() {
            if let (Ok(free), Ok(total)) = (fs2::available_space(&probe), fs2::total_space(&probe)) {
                return (free, total);
            }
        }
        match probe.parent() {
            Some(parent) if parent != probe => probe = parent.to_path_buf(),
            _ => break,
        }
    }
    (0, 0)
}

fn system_stats(state: &AppState, dest_dir: Option<&str>) -> SystemStats {
    let target = dest_dir
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(state.store.settings().dest_dir));
    let (free, total) = disk_for_path(&target);
    let cache = state.images.stats();
    SystemStats {
        disk_free_bytes: free,
        disk_total_bytes: total,
        cache_bytes: cache.bytes,
        cache_files: cache.files,
        app_data_dir: state.data_dir.to_string_lossy().to_string(),
        default_dest_dir: state.default_dest_dir.to_string_lossy().to_string(),
        catalog_cache_dir: state.catalog.cache_dir().to_string_lossy().to_string(),
        image_cache_dir: state.images.dir().to_string_lossy().to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

fn spawn_open(target: &str) -> Result<(), String> {
    let candidates: [(&str, Vec<&str>); 2] = [
        ("xdg-open", vec![target]),
        ("gio", vec!["open", target]),
    ];
    let mut last_error = String::new();
    for (program, args) in candidates {
        match Command::new(program).args(&args).spawn() {
            Ok(_) => return Ok(()),
            Err(err) => last_error = err.to_string(),
        }
    }
    Err(format!("Impossible d'ouvrir avec le système : {last_error}"))
}

// ------------------------------------------------------------------ commandes

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
fn get_bootstrap(state: State<'_, AppState>) -> Bootstrap {
    let settings = state.store.settings();
    let system = system_stats(&state, None);
    Bootstrap {
        settings,
        favorites: state.store.favorites(),
        catalog: state.catalog.status(),
        downloads: state.downloads.snapshot(),
        history: state.downloads.history(),
        system,
        plugins: state.plugins.clone(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.store.settings()
}

#[tauri::command]
fn update_settings(
    patch: Value,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<Settings, String> {
    let settings = state.store.update_settings(&patch)?;
    state.catalog.set_base_url(&settings.catalog_base_url);
    state
        .downloads
        .set_options(Some(settings.max_concurrent), Some(settings.segmented));
    let _ = fs::create_dir_all(&settings.dest_dir);
    let _ = app.emit("settings-updated", &settings);
    Ok(settings)
}

#[tauri::command]
fn get_system_stats(dest_dir: Option<String>, state: State<'_, AppState>) -> SystemStats {
    system_stats(&state, dest_dir.as_deref())
}

#[tauri::command]
fn toggle_favorite(id: String, state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state.store.toggle_favorite(&id)
}

#[tauri::command]
fn get_favorites(state: State<'_, AppState>) -> Vec<String> {
    state.store.favorites()
}

#[tauri::command]
fn catalog_status(state: State<'_, AppState>) -> CatalogStatus {
    state.catalog.status()
}

#[tauri::command]
async fn catalog_load(
    mode: String,
    state: State<'_, AppState>,
) -> Result<CatalogLoadResult, String> {
    state.catalog.load(cygnus_core::catalog::LoadMode::parse(&mode)).await
}

#[tauri::command]
async fn catalog_check_update(state: State<'_, AppState>) -> Result<UpdateInfo, String> {
    state.catalog.check_update().await
}

#[tauri::command]
async fn catalog_update(state: State<'_, AppState>) -> Result<CatalogLoadResult, String> {
    state.catalog.update().await
}

#[tauri::command]
fn catalog_query(query: CatalogQuery, state: State<'_, AppState>) -> QueryResult {
    let favorites = state.store.favorites();
    state.catalog.query(&query, &favorites)
}

#[tauri::command]
fn catalog_group(title_id: String, state: State<'_, AppState>) -> Vec<GameEntry> {
    state.catalog.group(&title_id)
}

#[tauri::command]
fn catalog_entry(id: String, state: State<'_, AppState>) -> Option<GameEntry> {
    state.catalog.entry(&id)
}

#[tauri::command]
fn catalog_featured(limit: Option<usize>, state: State<'_, AppState>) -> Vec<GameEntry> {
    state.catalog.featured(limit.unwrap_or(5))
}

#[tauri::command]
async fn cache_image(url: String, state: State<'_, AppState>) -> Result<CachedImage, String> {
    if cygnus_core::is_default_cover_url(&url) || !cygnus_core::models::is_http_url(&url) {
        return Ok(CachedImage {
            data_url: None,
            mime: None,
            cached: false,
            fallback: true,
            error: None,
        });
    }
    match state.images.get(&url).await {
        Ok(data) => Ok(CachedImage {
            data_url: Some(ImageCache::to_data_url(&data)),
            mime: Some(data.mime.clone()),
            cached: data.cached,
            fallback: false,
            error: None,
        }),
        Err(err) => Ok(CachedImage {
            data_url: None,
            mime: None,
            cached: false,
            fallback: true,
            error: Some(err),
        }),
    }
}

#[tauri::command]
fn clear_image_cache(state: State<'_, AppState>) -> Result<CacheStats, String> {
    state.images.clear()
}

#[tauri::command]
fn downloads_snapshot(state: State<'_, AppState>) -> DownloadEvent {
    state.downloads.snapshot()
}

#[tauri::command]
fn downloads_enqueue(
    request: EnqueueRequest,
    state: State<'_, AppState>,
) -> Result<DownloadItem, String> {
    state.downloads.enqueue(request)
}

#[tauri::command]
fn downloads_enqueue_many(
    requests: Vec<EnqueueRequest>,
    state: State<'_, AppState>,
) -> Result<Vec<DownloadItem>, String> {
    state.downloads.enqueue_many(requests)
}

#[tauri::command]
fn downloads_pause(id: String, state: State<'_, AppState>) -> bool {
    state.downloads.pause(&id)
}

#[tauri::command]
fn downloads_resume(id: String, state: State<'_, AppState>) -> bool {
    state.downloads.resume(&id)
}

#[tauri::command]
fn downloads_cancel(id: String, state: State<'_, AppState>) -> bool {
    state.downloads.cancel(&id)
}

#[tauri::command]
fn downloads_retry(id: String, state: State<'_, AppState>) -> bool {
    state.downloads.retry(&id)
}

#[tauri::command]
fn downloads_remove(id: String, state: State<'_, AppState>) -> bool {
    state.downloads.remove(&id)
}

#[tauri::command]
fn downloads_clear_completed(state: State<'_, AppState>) -> usize {
    state.downloads.clear_completed()
}

#[tauri::command]
fn history_list(state: State<'_, AppState>) -> Vec<HistoryEntry> {
    state.downloads.history()
}

#[tauri::command]
fn history_clear(state: State<'_, AppState>) {
    state.downloads.clear_history();
}

#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    if !cygnus_core::models::is_http_url(&url) {
        return Err("Seules les adresses http:// et https:// peuvent être ouvertes.".to_string());
    }
    spawn_open(url.trim())
}

#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    let target = PathBuf::from(path.trim());
    let path = if target.is_file() {
        target
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or(target.clone())
    } else {
        target
    };
    if !path.exists() {
        return Err("Dossier introuvable.".to_string());
    }
    spawn_open(&path.to_string_lossy())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let (data_dir, config_dir) = app_paths();
            let _ = fs::create_dir_all(&data_dir);
            let _ = fs::create_dir_all(&config_dir);

            let store = Arc::new(AppStore::open(config_dir.join("store.json")));
            let settings = store.settings();
            let _ = fs::create_dir_all(&settings.dest_dir);

            let catalog = Arc::new(CatalogService::new(
                &settings.catalog_base_url,
                data_dir.join("catalog"),
            ));
            let registry = Arc::new(HostRegistry::with_defaults());
            let plugins = registry.list();
            let handle = app.handle().clone();
            let on_event: EventCallback = Arc::new(move |event| {
                let _ = handle.emit("downloads-updated", &event);
            });
            let downloads = DownloadManager::new(
                ManagerConfig::new(PathBuf::from(&settings.dest_dir), data_dir.join("downloads"))
                    .with_max_concurrent(settings.max_concurrent)
                    .with_segmented(settings.segmented)
                    .with_registry(registry)
                    .with_on_event(on_event),
            );
            let loop_manager = downloads.clone();
            tauri::async_runtime::spawn(async move {
                loop_manager.run_loop().await;
            });

            let images = ImageCache::new(data_dir.join("images"));
            let default_dest_dir = cygnus_core::default_download_dir();
            app.manage(AppState {
                store,
                catalog,
                downloads,
                images,
                data_dir,
                config_dir,
                default_dest_dir,
                plugins,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_version,
            get_bootstrap,
            get_settings,
            update_settings,
            get_system_stats,
            toggle_favorite,
            get_favorites,
            catalog_status,
            catalog_load,
            catalog_check_update,
            catalog_update,
            catalog_query,
            catalog_group,
            catalog_entry,
            catalog_featured,
            cache_image,
            clear_image_cache,
            downloads_snapshot,
            downloads_enqueue,
            downloads_enqueue_many,
            downloads_pause,
            downloads_resume,
            downloads_cancel,
            downloads_retry,
            downloads_remove,
            downloads_clear_completed,
            history_list,
            history_clear,
            open_external,
            open_folder
        ])
        .run(tauri::generate_context!())
        .expect("Erreur au lancement de Cygnus Loader");
}
