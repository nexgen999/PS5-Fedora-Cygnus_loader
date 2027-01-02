//! Catalogue : lecture de l'export, cache disque, chargement léger ou complet,
//! mise à jour incrémentale, filtres, tri et regroupement par titleId.

use crate::models::{
    build_title_index, entry_kind, parse_entries, parse_index, CatalogFile, CatalogIndex, EntryKind,
    GameEntry,
};
use chrono::Utc;
use flate2::read::GzDecoder;
use reqwest::header::{ACCEPT_ENCODING, CACHE_CONTROL};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::Duration;
use url::Url;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LoadMode {
    Light,
    Full,
}

impl LoadMode {
    pub fn parse(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("full") {
            LoadMode::Full
        } else {
            LoadMode::Light
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            LoadMode::Light => "light",
            LoadMode::Full => "full",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct LoadedFile {
    pub path: String,
    pub bytes: u64,
    pub count: u64,
    pub label: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
struct Manifest {
    mode: String,
    generated_at: Option<String>,
    loaded_at: Option<String>,
    active_files: Vec<LoadedFile>,
    pieces: Vec<LoadedFile>,
    full_file: Option<LoadedFile>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct FacetItem {
    pub value: String,
    pub label: String,
    pub count: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Facets {
    pub categories: Vec<FacetItem>,
    pub sources: Vec<FacetItem>,
    pub nps_types: Vec<FacetItem>,
    pub genres: Vec<FacetItem>,
    pub total_loaded: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct EntrySummary {
    pub id: String,
    pub title_id: String,
    pub title: String,
    pub category: String,
    pub catalog_source: String,
    pub catalog_source_name: String,
    pub version: String,
    pub size: String,
    pub size_bytes: u64,
    pub release_date: Option<String>,
    pub genres: Vec<String>,
    pub icon: Option<String>,
    pub banner: Option<String>,
    pub has_updates: bool,
    pub rating: Option<f64>,
    pub metacritic: Option<f64>,
    pub nps_type: Option<String>,
    pub kind: EntryKind,
}

impl From<&GameEntry> for EntrySummary {
    fn from(e: &GameEntry) -> Self {
        Self {
            id: e.id.clone(),
            title_id: e.title_id.clone(),
            title: e.title.clone(),
            category: e.category.clone(),
            catalog_source: e.catalog_source.clone(),
            catalog_source_name: e.catalog_source_name.clone(),
            version: e.version.clone(),
            size: e.size.clone(),
            size_bytes: e.size_bytes,
            release_date: e.release_date.clone(),
            genres: e.genres.clone(),
            icon: e.icon.clone(),
            banner: e.banner.clone(),
            has_updates: e.has_updates,
            rating: e.rating,
            metacritic: e.metacritic,
            nps_type: e.nps_type.clone(),
            kind: entry_kind(e),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogQuery {
    pub search: String,
    pub category: Option<String>,
    pub source: Option<String>,
    pub nps_type: Option<String>,
    pub genre: Option<String>,
    pub favorites_only: bool,
    pub sort: String,
    pub offset: usize,
    pub limit: usize,
}

impl Default for CatalogQuery {
    fn default() -> Self {
        Self {
            search: String::new(),
            category: None,
            source: None,
            nps_type: None,
            genre: None,
            favorites_only: false,
            sort: "date-desc".to_string(),
            offset: 0,
            limit: 60,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct QueryResult {
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    pub items: Vec<EntrySummary>,
    pub facets: Facets,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    pub label: String,
    pub bytes: Option<u64>,
    pub old_bytes: Option<u64>,
    pub change: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateInfo {
    pub available: bool,
    pub current_generated_at: Option<String>,
    pub remote_generated_at: Option<String>,
    pub index_changed: bool,
    pub changed_files: Vec<FileChange>,
    pub new_files: Vec<String>,
    pub removed_files: Vec<String>,
    pub relevant_files: usize,
    pub mode: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogStatus {
    pub loaded: bool,
    pub mode: String,
    pub generated_at: Option<String>,
    pub entry_count: usize,
    pub total_entries: Option<u64>,
    pub main_entries: Option<u64>,
    pub nps_entries: Option<u64>,
    pub files_total: usize,
    pub files_loaded: usize,
    pub loaded_bytes: u64,
    pub categories: Vec<String>,
    pub nps_types: Vec<String>,
    pub update_available: bool,
    pub pending_update: Option<UpdateInfo>,
    pub offline: bool,
    pub last_error: Option<String>,
    pub loaded_at: Option<String>,
    pub index_by_category: Vec<FacetItem>,
    pub index_by_source: Vec<FacetItem>,
    pub index_by_nps_type: Vec<FacetItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogLoadResult {
    pub status: CatalogStatus,
    pub offline: bool,
    pub downloaded_files: Vec<String>,
    pub reused_files: Vec<String>,
}

struct CatalogInner {
    index: Option<CatalogIndex>,
    manifest: Manifest,
    entries: Vec<GameEntry>,
    title_index: HashMap<String, Vec<usize>>,
    id_index: HashMap<String, usize>,
    offline: bool,
    last_error: Option<String>,
    pending_update: Option<UpdateInfo>,
}

impl Default for CatalogInner {
    fn default() -> Self {
        Self {
            index: None,
            manifest: Manifest::default(),
            entries: Vec::new(),
            title_index: HashMap::new(),
            id_index: HashMap::new(),
            offline: false,
            last_error: None,
            pending_update: None,
        }
    }
}

pub struct CatalogService {
    client: reqwest::Client,
    base_url: RwLock<String>,
    cache_dir: PathBuf,
    inner: RwLock<CatalogInner>,
    update_lock: tokio::sync::Mutex<()>,
}

impl CatalogService {
    /// Ouvre le service et restaure immédiatement le catalogue en cache (hors ligne).
    pub fn new(base_url: &str, cache_dir: impl AsRef<Path>) -> Self {
        let cache_dir = cache_dir.as_ref().to_path_buf();
        let _ = fs::create_dir_all(cache_dir.join("files"));
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(180))
            .redirect(reqwest::redirect::Policy::limited(10))
            .user_agent(format!("CygnusLoader/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default();
        let mut service = Self {
            client,
            base_url: RwLock::new(crate::store::normalize_base_url(base_url).unwrap_or_else(|| {
                crate::store::DEFAULT_CATALOG_URL.to_string()
            })),
            cache_dir,
            inner: RwLock::new(CatalogInner::default()),
            update_lock: tokio::sync::Mutex::new(()),
        };
        service.restore_cache();
        service
    }

    pub fn set_base_url(&self, base_url: &str) {
        if let Some(normalized) = crate::store::normalize_base_url(base_url) {
            if let Ok(mut guard) = self.base_url.write() {
                *guard = normalized;
            }
        }
    }

    pub fn base_url(&self) -> String {
        self.base_url.read().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    fn index_cache_path(&self) -> PathBuf {
        self.cache_dir.join("index.json")
    }

    fn manifest_cache_path(&self) -> PathBuf {
        self.cache_dir.join("manifest.json")
    }

    fn piece_cache_path(&self, export_path: &str) -> PathBuf {
        let safe: String = export_path
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let safe = safe.trim_matches('_').to_string();
        self.cache_dir.join("files").join(format!("{safe}.cache"))
    }

    fn file_url(&self, base_url: &str, export_path: &str) -> Result<Url, String> {
        let base = Url::parse(base_url).map_err(|e| format!("Adresse du catalogue invalide : {e}"))?;
        let rel = export_path
            .trim_start_matches('/')
            .strip_prefix("export/")
            .unwrap_or_else(|| export_path.trim_start_matches('/'));
        base.join(rel).map_err(|e| format!("Adresse de fichier invalide : {e}"))
    }

    fn parse_piece_bytes(&self, bytes: &[u8], export_path: &str, prefix: &str) -> Result<Vec<GameEntry>, String> {
        let raw: Vec<u8> = if export_path.ends_with(".gz") {
            let mut decoder = GzDecoder::new(bytes);
            let mut out = Vec::new();
            decoder
                .read_to_end(&mut out)
                .map_err(|e| format!("Décompression de {export_path} impossible : {e}"))?;
            out
        } else {
            bytes.to_vec()
        };
        let value: Value = serde_json::from_slice(&raw)
            .map_err(|e| format!("JSON invalide dans {export_path} : {e}"))?;
        match &value {
            Value::Array(_) => Ok(parse_entries(&value, prefix)),
            Value::Object(obj) => {
                if let Some(entries) = obj.get("entries") {
                    Ok(parse_entries(entries, prefix))
                } else if let Some(entries) = obj.get("items").or_else(|| obj.get("games")).or_else(|| obj.get("data")) {
                    Ok(parse_entries(entries, prefix))
                } else {
                    Err(format!("Aucune liste d'entrées dans {export_path}."))
                }
            }
            _ => Err(format!("Format inattendu dans {export_path}.")),
        }
    }

    fn read_cached_piece(&self, export_path: &str) -> Result<(Vec<u8>, Vec<GameEntry>), String> {
        let path = self.piece_cache_path(export_path);
        let bytes = fs::read(&path).map_err(|e| format!("Cache illisible pour {export_path} : {e}"))?;
        if bytes.is_empty() {
            return Err(format!("Cache vide pour {export_path}."));
        }
        let prefix = export_path
            .rsplit('/')
            .next()
            .unwrap_or("export")
            .trim_end_matches(".gz")
            .trim_end_matches(".json");
        let entries = self.parse_piece_bytes(&bytes, export_path, prefix)?;
        Ok((bytes, entries))
    }

    fn restore_cache(&mut self) {
        let manifest: Manifest = fs::read_to_string(self.manifest_cache_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let index: Option<CatalogIndex> = fs::read_to_string(self.index_cache_path())
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .map(|v| parse_index(&v));

        let mode = if manifest.mode.eq_ignore_ascii_case("full") { "full" } else { "light" };
        let mut entries: Vec<GameEntry> = Vec::new();
        let mut files_loaded = 0usize;
        let mut loaded_bytes = 0u64;
        let mut restore_ok = true;

        if mode == "full" {
            if let Some(full) = &manifest.full_file {
                match self.read_cached_piece(&full.path) {
                    Ok((bytes, list)) => {
                        entries = list;
                        files_loaded = 1;
                        loaded_bytes = bytes.len() as u64;
                    }
                    Err(_) => restore_ok = false,
                }
            } else {
                restore_ok = false;
            }
        }
        if mode == "light" || !restore_ok {
            entries.clear();
            files_loaded = 0;
            loaded_bytes = 0;
            restore_ok = true;
            for file in &manifest.active_files {
                match self.read_cached_piece(&file.path) {
                    Ok((bytes, list)) => {
                        entries.extend(list);
                        files_loaded += 1;
                        loaded_bytes += bytes.len() as u64;
                    }
                    Err(_) => {
                        restore_ok = false;
                        break;
                    }
                }
            }
        }
        if !restore_ok {
            entries.clear();
            files_loaded = 0;
            loaded_bytes = 0;
        }

        let title_index = build_title_index(&entries);
        let mut id_index = HashMap::with_capacity(entries.len());
        for (i, e) in entries.iter().enumerate() {
            id_index.entry(e.id.clone()).or_insert(i);
        }
        let mut inner = self.inner.write().unwrap_or_else(|p| p.into_inner());
        inner.entries = entries;
        inner.title_index = title_index;
        inner.id_index = id_index;
        inner.index = index;
        inner.manifest = manifest;
        if inner.entries.is_empty() {
            inner.manifest.active_files.clear();
            inner.manifest.full_file = None;
        }
        let _ = files_loaded;
        let _ = loaded_bytes;
    }

    fn save_manifest(&self, manifest: &Manifest) {
        let _ = fs::create_dir_all(&self.cache_dir);
        if let Ok(data) = serde_json::to_vec_pretty(manifest) {
            let tmp = self.manifest_cache_path().with_extension("json.tmp");
            if fs::write(&tmp, data).is_ok() {
                let _ = fs::rename(&tmp, self.manifest_cache_path());
            }
        }
    }

    fn save_index(&self, index: &CatalogIndex) {
        let _ = fs::create_dir_all(&self.cache_dir);
        if let Ok(data) = serde_json::to_vec(index) {
            let tmp = self.index_cache_path().with_extension("json.tmp");
            if fs::write(&tmp, data).is_ok() {
                let _ = fs::rename(&tmp, self.index_cache_path());
            }
        }
    }

    async fn fetch_index_remote(&self, base_url: &str) -> Result<CatalogIndex, String> {
        let base = Url::parse(base_url).map_err(|e| format!("Adresse du catalogue invalide : {e}"))?;
        let url = base.join("index.json").map_err(|e| format!("Adresse de index.json invalide : {e}"))?;
        let resp = self
            .client
            .get(url)
            .header(CACHE_CONTROL, "no-cache")
            .send()
            .await
            .map_err(|e| format!("Impossible de joindre l'export du store : {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("L'export du store a répondu HTTP {}.", resp.status().as_u16()));
        }
        let text = resp.text().await.map_err(|e| format!("Lecture de index.json impossible : {e}"))?;
        let value: Value = serde_json::from_str(&text).map_err(|e| format!("index.json invalide : {e}"))?;
        if !value.is_object() {
            return Err("index.json n'est pas un objet JSON.".to_string());
        }
        Ok(parse_index(&value))
    }

    async fn download_file(&self, base_url: &str, file: &CatalogFile) -> Result<Vec<u8>, String> {
        let url = self.file_url(base_url, &file.path)?;
        let resp = self
            .client
            .get(url)
            .header(ACCEPT_ENCODING, "identity")
            .header(CACHE_CONTROL, "no-cache")
            .send()
            .await
            .map_err(|e| format!("Téléchargement de {} impossible : {e}", file.path))?;
        if !resp.status().is_success() {
            return Err(format!(
                "Téléchargement de {} impossible (HTTP {}).",
                file.path,
                resp.status().as_u16()
            ));
        }
        if let Some(len) = resp.content_length() {
            if len > 350 * 1024 * 1024 {
                return Err(format!("Fichier {} trop volumineux.", file.path));
            }
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Lecture de {} impossible : {e}", file.path))?
            .to_vec();
        if bytes.is_empty() {
            return Err(format!("Le fichier {} est vide.", file.path));
        }
        if bytes.len() > 350 * 1024 * 1024 {
            return Err(format!("Fichier {} trop volumineux.", file.path));
        }
        Ok(bytes)
    }

    async fn load_piece(
        &self,
        base_url: &str,
        file: &CatalogFile,
        previous: Option<&LoadedFile>,
        downloaded: &mut Vec<String>,
        reused: &mut Vec<String>,
    ) -> Result<(Vec<GameEntry>, LoadedFile), String> {
        let cache_path = self.piece_cache_path(&file.path);
        let prefix = file
            .platform
            .as_deref()
            .or(file.group.as_deref())
            .unwrap_or("export");

        // Réutilisation incrémentale : même chemin, même taille annoncée, cache présent.
        let cache_ok = previous
            .map(|p| p.path == file.path && (file.bytes.is_none() || Some(p.bytes) == file.bytes))
            .unwrap_or(false)
            && cache_path.is_file();
        if cache_ok {
            let meta_len = fs::metadata(&cache_path).map(|m| m.len()).unwrap_or(0);
            if meta_len > 0 && (file.bytes.is_none() || file.bytes == Some(meta_len)) {
                if let Ok((_bytes, entries)) = self.read_cached_piece(&file.path) {
                    reused.push(file.path.clone());
                    let count = entries.len() as u64;
                    return Ok((
                        entries,
                        LoadedFile {
                            path: file.path.clone(),
                            bytes: meta_len,
                            count,
                            label: file.label.clone(),
                        },
                    ));
                }
            }
        }

        match self.download_file(base_url, file).await {
            Ok(bytes) => {
                let entries = self.parse_piece_bytes(&bytes, &file.path, prefix)?;
                // Le cache est écrit seulement après un parsing réussi.
                if let Some(parent) = cache_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let tmp = cache_path.with_extension("cache.tmp");
                if fs::write(&tmp, &bytes).is_ok() {
                    let _ = fs::rename(&tmp, &cache_path);
                }
                downloaded.push(file.path.clone());
                let count = entries.len() as u64;
                Ok((
                    entries,
                    LoadedFile {
                        path: file.path.clone(),
                        bytes: bytes.len() as u64,
                        count,
                        label: file.label.clone(),
                    },
                ))
            }
            Err(err) => {
                // Repli hors ligne : si le cache existe et se lit, on l'utilise.
                if cache_path.is_file() {
                    if let Ok((bytes, entries)) = self.read_cached_piece(&file.path) {
                        reused.push(file.path.clone());
                        let count = entries.len() as u64;
                        return Ok((
                            entries,
                            LoadedFile {
                                path: file.path.clone(),
                                bytes: bytes.len() as u64,
                                count,
                                label: file.label.clone(),
                            },
                        ));
                    }
                }
                Err(err)
            }
        }
    }

    /// Fichiers du chargement léger : catalogues principaux (`group: base`).
    /// Les nouveaux groupes inconnus sont acceptés ; NoPayStation reste pour le mode complet.
    fn light_files(index: &CatalogIndex) -> Vec<CatalogFile> {
        let pieces: Vec<&CatalogFile> = index.files.iter().filter(|f| f.is_catalog_piece()).collect();
        let base: Vec<CatalogFile> = pieces
            .iter()
            .filter(|f| f.is_base_catalog())
            .map(|f| (*f).clone())
            .collect();
        if !base.is_empty() {
            return base;
        }
        let non_nps: Vec<CatalogFile> = pieces
            .iter()
            .filter(|f| {
                !f.group
                    .as_deref()
                    .map(|g| g.eq_ignore_ascii_case("nopaystation"))
                    .unwrap_or(false)
            })
            .map(|f| (*f).clone())
            .collect();
        if !non_nps.is_empty() {
            return non_nps;
        }
        pieces.into_iter().cloned().collect()
    }

    fn find_piece<'a>(pieces: &'a [LoadedFile], path: &str) -> Option<&'a LoadedFile> {
        pieces.iter().find(|p| p.path == path)
    }

    fn upsert_piece(pieces: &mut Vec<LoadedFile>, item: LoadedFile) {
        if let Some(existing) = pieces.iter_mut().find(|p| p.path == item.path) {
            *existing = item;
        } else {
            pieces.push(item);
        }
    }

    /// Charge le catalogue depuis l'export. En cas de panne réseau, le cache
    /// déjà chargé reste utilisé (`offline: true`).
    pub async fn load(&self, mode: LoadMode) -> Result<CatalogLoadResult, String> {
        let _guard = self.update_lock.lock().await;
        let base_url = self.base_url();
        let remote_index = match self.fetch_index_remote(&base_url).await {
            Ok(index) => index,
            Err(err) => {
                let mut inner = self.inner.write().unwrap_or_else(|p| p.into_inner());
                if inner.entries.is_empty() {
                    inner.last_error = Some(err.clone());
                    return Err(err);
                }
                inner.offline = true;
                inner.last_error = Some(err);
                let status = Self::status_from(&inner);
                return Ok(CatalogLoadResult {
                    status,
                    offline: true,
                    downloaded_files: Vec::new(),
                    reused_files: Vec::new(),
                });
            }
        };

        // Garde une copie de l'ancien manifeste pour le calcul incrémental.
        let old_manifest = self
            .inner
            .read()
            .map(|g| g.manifest.clone())
            .unwrap_or_default();

        let mut downloaded = Vec::new();
        let mut reused = Vec::new();
        let mut entries: Vec<GameEntry> = Vec::new();
        let mut active_files: Vec<LoadedFile> = Vec::new();
        let mut pieces = old_manifest.pieces.clone();
        let mut full_file: Option<LoadedFile> = old_manifest.full_file.clone();

        let mut used_full_single = false;
        if mode == LoadMode::Full {
            let single = remote_index
                .files
                .iter()
                .find(|f| f.is_full_gzip())
                .or_else(|| remote_index.files.iter().find(|f| f.is_full_json()))
                .cloned();
            if let Some(file) = single {
                let previous = old_manifest.full_file.as_ref().filter(|p| p.path == file.path);
                let (list, loaded) = self
                    .load_piece(&base_url, &file, previous, &mut downloaded, &mut reused)
                    .await?;
                entries = list;
                full_file = Some(loaded);
                active_files.clear();
                used_full_single = true;
            }
        }

        if !used_full_single {
            let desired: Vec<CatalogFile> = if mode == LoadMode::Full {
                remote_index.files.iter().filter(|f| f.is_catalog_piece()).cloned().collect()
            } else {
                Self::light_files(&remote_index)
            };
            if desired.is_empty() {
                return Err("L'export ne contient aucun fichier de catalogue lisible.".to_string());
            }
            for file in &desired {
                let previous = Self::find_piece(&old_manifest.pieces, &file.path);
                match self
                    .load_piece(&base_url, file, previous, &mut downloaded, &mut reused)
                    .await
                {
                    Ok((list, loaded)) => {
                        entries.extend(list);
                        Self::upsert_piece(&mut pieces, loaded.clone());
                        active_files.push(loaded);
                    }
                    Err(err) => {
                        // Un fichier en échec ne doit pas casser les autres.
                        if desired.len() == 1 {
                            return Err(err);
                        }
                        let mut inner = self.inner.write().unwrap_or_else(|p| p.into_inner());
                        if inner.entries.is_empty() {
                            inner.last_error = Some(err.clone());
                            return Err(format!("Chargement du catalogue impossible : {err}"));
                        }
                    }
                }
            }
            if entries.is_empty() && desired.len() > 1 {
                return Err("Aucun fichier du catalogue n'a pu être chargé.".to_string());
            }
        }

        // Compte réel des entrées par fichier actif.
        let total_loaded = entries.len() as u64;
        if !active_files.is_empty() {
            let sum: u64 = active_files.iter().map(|f| f.count).sum();
            if sum == 0 && total_loaded > 0 {
                if let Some(first) = active_files.first_mut() {
                    first.count = total_loaded;
                }
            }
        } else if let Some(full) = full_file.as_mut() {
            full.count = total_loaded;
        }

        let loaded_at = Some(Utc::now().to_rfc3339());
        let generated_at = remote_index
            .generated_at
            .clone()
            .or_else(|| old_manifest.generated_at.clone());
        let new_manifest = Manifest {
            mode: mode.as_str().to_string(),
            generated_at: generated_at.clone(),
            loaded_at: loaded_at.clone(),
            active_files: active_files.clone(),
            pieces,
            full_file: full_file.clone(),
        };

        self.save_index(&remote_index);
        self.save_manifest(&new_manifest);

        let title_index = build_title_index(&entries);
        let mut id_index = HashMap::with_capacity(entries.len());
        for (i, e) in entries.iter().enumerate() {
            id_index.entry(e.id.clone()).or_insert(i);
        }

        let mut inner = self.inner.write().unwrap_or_else(|p| p.into_inner());
        inner.entries = entries;
        inner.title_index = title_index;
        inner.id_index = id_index;
        inner.index = Some(remote_index);
        inner.manifest = new_manifest;
        inner.offline = false;
        inner.last_error = None;
        inner.pending_update = None;
        let status = Self::status_from(&inner);
        Ok(CatalogLoadResult {
            status,
            offline: false,
            downloaded_files: downloaded,
            reused_files: reused,
        })
    }

    /// Compare `generatedAt` et les tailles de fichiers avec l'export distant.
    pub async fn check_update(&self) -> Result<UpdateInfo, String> {
        let _guard = self.update_lock.lock().await;
        let base_url = self.base_url();
        let remote = self.fetch_index_remote(&base_url).await?;
        let mut inner = self.inner.write().unwrap_or_else(|p| p.into_inner());
        let info = Self::compute_update(&inner, &remote);
        inner.pending_update = Some(info.clone());
        Ok(info)
    }

    fn compute_update(inner: &CatalogInner, remote: &CatalogIndex) -> UpdateInfo {
        let mode = if inner.manifest.mode.eq_ignore_ascii_case("full") { "full" } else { "light" };
        let loaded = !inner.entries.is_empty();
        let current_generated_at = inner
            .manifest
            .generated_at
            .clone()
            .or_else(|| inner.index.as_ref().and_then(|i| i.generated_at.clone()));
        let remote_generated_at = remote.generated_at.clone();
        let index_changed = current_generated_at != remote_generated_at;
        let mut changed_files = Vec::new();
        let mut removed_files = Vec::new();
        let mut relevant_files = 0usize;

        let mut check_piece = |file: &CatalogFile, previous: Option<&LoadedFile>| {
            relevant_files += 1;
            match previous {
                None => changed_files.push(FileChange {
                    path: file.path.clone(),
                    label: file.label.clone().unwrap_or_else(|| file.path.clone()),
                    bytes: file.bytes,
                    old_bytes: None,
                    change: "new".to_string(),
                }),
                Some(prev) => {
                    let bytes_differ = match file.bytes {
                        Some(b) => b != prev.bytes,
                        None => false,
                    };
                    if bytes_differ || file.path != prev.path {
                        changed_files.push(FileChange {
                            path: file.path.clone(),
                            label: file.label.clone().unwrap_or_else(|| file.path.clone()),
                            bytes: file.bytes,
                            old_bytes: Some(prev.bytes),
                            change: "changed".to_string(),
                        });
                    }
                }
            }
        };

        if mode == "full" {
            if let Some(full) = inner.manifest.full_file.as_ref() {
                let remote_single = remote
                    .files
                    .iter()
                    .find(|f| f.is_full_gzip())
                    .or_else(|| remote.files.iter().find(|f| f.is_full_json()));
                match remote_single {
                    Some(file) => check_piece(file, Some(full)),
                    None => removed_files.push(full.path.clone()),
                }
                if remote_single.is_none() {
                    for file in remote.files.iter().filter(|f| f.is_catalog_piece()) {
                        check_piece(file, Self::find_piece(&inner.manifest.pieces, &file.path));
                    }
                }
            } else {
                for file in remote.files.iter().filter(|f| f.is_catalog_piece()) {
                    check_piece(file, Self::find_piece(&inner.manifest.pieces, &file.path));
                }
            }
        } else {
            let desired = Self::light_files(remote);
            for file in &desired {
                check_piece(file, Self::find_piece(&inner.manifest.pieces, &file.path));
            }
            for old in &inner.manifest.active_files {
                if !desired.iter().any(|f| f.path == old.path) {
                    removed_files.push(old.path.clone());
                }
            }
        }

        let old_paths: HashSet<String> = inner
            .index
            .as_ref()
            .map(|i| i.files.iter().map(|f| f.path.clone()).collect())
            .unwrap_or_default();
        let new_files: Vec<String> = if old_paths.is_empty() {
            Vec::new()
        } else {
            remote
                .files
                .iter()
                .filter(|f| !old_paths.contains(&f.path))
                .map(|f| f.path.clone())
                .collect()
        };

        let available = index_changed || !changed_files.is_empty() || !removed_files.is_empty() || !loaded;
        UpdateInfo {
            available,
            current_generated_at,
            remote_generated_at,
            index_changed,
            changed_files,
            new_files,
            removed_files,
            relevant_files,
            mode: mode.to_string(),
        }
    }

    /// Applique la mise à jour incrémentale dans le mode courant.
    pub async fn update(&self) -> Result<CatalogLoadResult, String> {
        let mode = {
            let inner = self.inner.read().unwrap_or_else(|p| p.into_inner());
            LoadMode::parse(&inner.manifest.mode)
        };
        self.load(mode).await
    }

    fn status_from(inner: &CatalogInner) -> CatalogStatus {
        let index = inner.index.as_ref();
        let loaded = !inner.entries.is_empty();
        let is_full_single = inner.manifest.mode.eq_ignore_ascii_case("full") && inner.manifest.full_file.is_some();
        let files_loaded = if is_full_single {
            if loaded { 1 } else { 0 }
        } else {
            inner.manifest.active_files.len()
        };
        let loaded_bytes = if is_full_single {
            inner.manifest.full_file.as_ref().map(|f| f.bytes).unwrap_or(0)
        } else {
            inner.manifest.active_files.iter().map(|f| f.bytes).sum()
        };
        let index_by_category = index
            .map(|i| {
                i.by_category()
                    .into_iter()
                    .map(|(value, count)| FacetItem { label: value.clone(), value, count })
                    .collect()
            })
            .unwrap_or_default();
        let index_by_source = index
            .map(|i| {
                let names: HashMap<String, String> = i
                    .files
                    .iter()
                    .filter_map(|f| {
                        let id = f.path.split('/').next_back()?.trim_end_matches(".json").to_string();
                        let label = f.label.clone().unwrap_or_else(|| id.clone());
                        Some((id, label))
                    })
                    .collect();
                let pieces = i.files.iter().filter(|f| f.is_catalog_piece());
                let counts = i.by_source();
                let mut out: Vec<FacetItem> = counts
                    .into_iter()
                    .map(|(value, count)| {
                        let label = names
                            .get(&value)
                            .cloned()
                            .unwrap_or_else(|| value.clone());
                        let label = if label == value {
                            // Source du catalogue principal : libellé plus lisible.
                            friendly_source(&value).to_string()
                        } else {
                            label
                        };
                        let _ = &pieces;
                        FacetItem { value, label, count }
                    })
                    .collect();
                out.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
                out
            })
            .unwrap_or_default();
        let index_by_nps_type = index
            .map(|i| {
                i.by_nps_type()
                    .into_iter()
                    .map(|(value, count)| FacetItem { label: value.clone(), value, count })
                    .collect()
            })
            .unwrap_or_default();

        CatalogStatus {
            loaded,
            mode: if inner.manifest.mode.is_empty() { "none".to_string() } else { inner.manifest.mode.clone() },
            generated_at: inner
                .manifest
                .generated_at
                .clone()
                .or_else(|| index.and_then(|i| i.generated_at.clone())),
            entry_count: inner.entries.len(),
            total_entries: index.and_then(|i| i.total_entries()),
            main_entries: index.and_then(|i| i.main_entries()),
            nps_entries: index.and_then(|i| i.nps_entries()),
            files_total: index.map(|i| i.files.len()).unwrap_or(0),
            files_loaded,
            loaded_bytes,
            categories: index.map(|i| i.categories.clone()).unwrap_or_default(),
            nps_types: index.map(|i| i.nps_types.clone()).unwrap_or_default(),
            update_available: inner.pending_update.as_ref().map(|u| u.available).unwrap_or(false),
            pending_update: inner.pending_update.clone(),
            offline: inner.offline,
            last_error: inner.last_error.clone(),
            loaded_at: inner.manifest.loaded_at.clone(),
            index_by_category,
            index_by_source,
            index_by_nps_type,
        }
    }

    pub fn status(&self) -> CatalogStatus {
        let inner = self.inner.read().unwrap_or_else(|p| p.into_inner());
        Self::status_from(&inner)
    }

    /// Filtre, trie et pagine les entrées chargées. Reproduit la recherche du site :
    /// titre, titleId, description et genres.
    pub fn query(&self, q: &CatalogQuery, favorites: &[String]) -> QueryResult {
        let inner = self.inner.read().unwrap_or_else(|p| p.into_inner());
        query_entries(&inner.entries, q, favorites, build_facets(&inner.entries))
    }

    /// Entrées complètes qui partagent le même titleId (jeu, DLC, mises à jour).
    pub fn group(&self, title_id: &str) -> Vec<GameEntry> {
        let key = title_id.trim().to_uppercase();
        if key.is_empty() || key == "N/A" {
            return Vec::new();
        }
        let inner = self.inner.read().unwrap_or_else(|p| p.into_inner());
        let mut out: Vec<GameEntry> = inner
            .title_index
            .get(&key)
            .map(|indices| indices.iter().filter_map(|i| inner.entries.get(*i).cloned()).collect())
            .unwrap_or_default();
        sort_group(&mut out);
        out
    }

    pub fn entry(&self, id: &str) -> Option<GameEntry> {
        let inner = self.inner.read().unwrap_or_else(|p| p.into_inner());
        inner.id_index.get(id).and_then(|i| inner.entries.get(*i)).cloned()
    }

    /// Sélection « à la une » pour le tableau de bord.
    pub fn featured(&self, limit: usize) -> Vec<GameEntry> {
        let inner = self.inner.read().unwrap_or_else(|p| p.into_inner());
        let mut candidates: Vec<&GameEntry> = inner
            .entries
            .iter()
            .filter(|e| entry_kind(e) == EntryKind::Game && (e.banner.is_some() || e.icon.is_some()))
            .collect();
        candidates.sort_by(|a, b| featured_score(b).partial_cmp(&featured_score(a)).unwrap_or(std::cmp::Ordering::Equal));
        let mut out = Vec::new();
        let mut seen_titles: HashSet<String> = HashSet::new();
        let mut seen_groups: HashSet<String> = HashSet::new();
        for e in candidates {
            let title_key = e.title.to_lowercase();
            let group_key = format!("{}|{}", e.title_id.to_uppercase(), title_key);
            if seen_titles.contains(&title_key) || seen_groups.contains(&group_key) {
                continue;
            }
            if out.len() >= limit.max(1).min(10) {
                break;
            }
            seen_titles.insert(title_key);
            seen_groups.insert(group_key);
            out.push(e.clone());
        }
        out
    }
}

fn friendly_source(value: &str) -> &str {
    match value {
        "blackbox" => "BlackBox Catalog",
        "pippo" => "Pippo Catalog",
        "dlps" => "DLPS Catalog",
        "pfs" => "PFS Catalog",
        "superpsx" => "SuperPSX Catalog",
        "padrino" => "Padrino Store",
        "evox" => "evoX-CoreOS APPS",
        "homebrew" => "Prospero Store (homebrew)",
        "ps3" => "PS3 Store",
        "nopaystation" => "NoPayStation",
        other => other,
    }
}

fn featured_score(e: &GameEntry) -> f64 {
    let mut score = 0.0;
    if e.banner.is_some() {
        score += 45.0;
    }
    if e.icon.is_some() {
        score += 20.0;
    }
    score += e.metacritic.unwrap_or(0.0).clamp(0.0, 100.0) * 0.6;
    score += e.rating.unwrap_or(0.0).clamp(0.0, 5.0) * 8.0;
    if e.category.eq_ignore_ascii_case("PS5") {
        score += 18.0;
    }
    if e.release_date.is_some() {
        score += 3.0;
    }
    score
}

fn sort_group(entries: &mut [GameEntry]) {
    entries.sort_by(|a, b| {
        let rank = |k: EntryKind| match k {
            EntryKind::Game => 0,
            EntryKind::Update => 1,
            EntryKind::Dlc => 2,
            EntryKind::Other => 3,
        };
        rank(entry_kind(a))
            .cmp(&rank(entry_kind(b)))
            .then_with(|| a.catalog_source_name.to_lowercase().cmp(&b.catalog_source_name.to_lowercase()))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then_with(|| a.version.cmp(&b.version))
    });
}

fn clean_filter(value: &Option<String>) -> Option<String> {
    let raw = value.as_deref()?.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("all") || raw.eq_ignore_ascii_case("tous") {
        None
    } else {
        Some(raw.to_lowercase())
    }
}

/// Fonction pure de filtrage, testable sans service.
pub fn matches_query(entry: &GameEntry, q: &CatalogQuery, favorite_ids: &HashSet<String>) -> bool {
    if q.favorites_only && !favorite_ids.contains(&entry.id) {
        return false;
    }
    if let Some(cat) = clean_filter(&q.category) {
        if entry.category.to_lowercase() != cat {
            return false;
        }
    }
    if let Some(src) = clean_filter(&q.source) {
        if entry.catalog_source.to_lowercase() != src {
            return false;
        }
    }
    if let Some(nps) = clean_filter(&q.nps_type) {
        match entry.nps_type.as_deref() {
            Some(v) if v.to_lowercase() == nps => {}
            _ => return false,
        }
    }
    if let Some(genre) = clean_filter(&q.genre) {
        if !entry.genres.iter().any(|g| g.to_lowercase() == genre) {
            return false;
        }
    }
    let needle = q.search.trim().to_lowercase();
    if !needle.is_empty() {
        let in_title = entry.title.to_lowercase().contains(&needle);
        let in_normalized = entry.normalized_title.to_lowercase().contains(&needle);
        let in_id = entry.title_id.to_lowercase().contains(&needle);
        let in_desc = entry.description.to_lowercase().contains(&needle);
        let in_genre = entry.genres.iter().any(|g| g.to_lowercase().contains(&needle));
        if !(in_title || in_normalized || in_id || in_desc || in_genre) {
            return false;
        }
    }
    true
}

fn sort_entries(items: &mut Vec<&GameEntry>, sort: &str) {
    let by_title = |a: &&GameEntry, b: &&GameEntry| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    };
    match sort.trim().to_lowercase().as_str() {
        "title-desc" => items.sort_by(|a, b| by_title(b, a)),
        "title-asc" => items.sort_by(by_title),
        "rating-desc" | "rating" => items.sort_by(|a, b| {
            let sa = a.metacritic.unwrap_or(0.0) + a.rating.unwrap_or(0.0) * 15.0;
            let sb = b.metacritic.unwrap_or(0.0) + b.rating.unwrap_or(0.0) * 15.0;
            sb.partial_cmp(&sa)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| by_title(a, b))
        }),
        "size-desc" => items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes).then_with(|| by_title(a, b))),
        "size-asc" => items.sort_by(|a, b| a.size_bytes.cmp(&b.size_bytes).then_with(|| by_title(a, b))),
        "date-asc" => items.sort_by(|a, b| {
            match (a.release_date.as_deref(), b.release_date.as_deref()) {
                (Some(da), Some(db)) => da.cmp(db).then_with(|| by_title(a, b)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => by_title(a, b),
            }
        }),
        // date-desc (défaut) : les dates inconnues passent à la fin.
        _ => items.sort_by(|a, b| {
            match (a.release_date.as_deref(), b.release_date.as_deref()) {
                (Some(da), Some(db)) => db.cmp(da).then_with(|| by_title(a, b)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => by_title(a, b),
            }
        }),
    }
}

pub fn build_facets(entries: &[GameEntry]) -> Facets {
    let mut cats: HashMap<String, (String, u64)> = HashMap::new();
    let mut sources: HashMap<String, (String, String, u64)> = HashMap::new();
    let mut types: HashMap<String, (String, u64)> = HashMap::new();
    let mut genres: HashMap<String, (String, u64)> = HashMap::new();
    for e in entries {
        if !e.category.trim().is_empty() {
            let key = e.category.to_lowercase();
            let slot = cats.entry(key).or_insert_with(|| (e.category.clone(), 0));
            slot.1 += 1;
        }
        if !e.catalog_source.trim().is_empty() {
            let key = e.catalog_source.to_lowercase();
            let slot = sources.entry(key).or_insert_with(|| {
                let label = if e.catalog_source_name.trim().is_empty() {
                    e.catalog_source.clone()
                } else {
                    e.catalog_source_name.clone()
                };
                (e.catalog_source.clone(), label, 0)
            });
            slot.2 += 1;
        }
        if let Some(nps) = e.nps_type.as_deref().filter(|s| !s.trim().is_empty()) {
            let key = nps.to_lowercase();
            let slot = types.entry(key).or_insert_with(|| (nps.to_string(), 0));
            slot.1 += 1;
        }
        let mut seen_genres: HashSet<String> = HashSet::new();
        for g in &e.genres {
            let trimmed = g.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = trimmed.to_lowercase();
            if !seen_genres.insert(key.clone()) {
                continue;
            }
            let slot = genres.entry(key).or_insert_with(|| (trimmed.to_string(), 0));
            slot.1 += 1;
        }
    }
    let priority = ["PS5", "PS4", "PS3", "PSV", "PSP", "PSX", "PSM", "Homebrew"];
    let mut categories: Vec<FacetItem> = cats
        .into_values()
        .map(|(label, count)| FacetItem { value: label.clone(), label, count })
        .collect();
    categories.sort_by(|a, b| {
        let pa = priority.iter().position(|p| p.eq_ignore_ascii_case(&a.value)).unwrap_or(usize::MAX);
        let pb = priority.iter().position(|p| p.eq_ignore_ascii_case(&b.value)).unwrap_or(usize::MAX);
        pa.cmp(&pb).then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });

    let mut sources: Vec<FacetItem> = sources
        .into_values()
        .map(|(value, label, count)| FacetItem { value, label, count })
        .collect();
    sources.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));

    let type_order = ["jeu", "dlc", "mise à jour"];
    let mut nps_types: Vec<FacetItem> = types
        .into_values()
        .map(|(label, count)| FacetItem { value: label.clone(), label, count })
        .collect();
    nps_types.sort_by(|a, b| {
        let pa = type_order.iter().position(|p| p.eq_ignore_ascii_case(&a.value)).unwrap_or(usize::MAX);
        let pb = type_order.iter().position(|p| p.eq_ignore_ascii_case(&b.value)).unwrap_or(usize::MAX);
        pa.cmp(&pb).then_with(|| a.label.cmp(&b.label))
    });

    let mut genres: Vec<FacetItem> = genres
        .into_values()
        .map(|(label, count)| FacetItem { value: label.clone(), label, count })
        .collect();
    genres.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase())));

    Facets {
        categories,
        sources,
        nps_types,
        genres,
        total_loaded: entries.len(),
    }
}

fn query_entries(
    entries: &[GameEntry],
    q: &CatalogQuery,
    favorites: &[String],
    facets: Facets,
) -> QueryResult {
    let favorite_ids: HashSet<String> = favorites.iter().cloned().collect();
    let mut filtered: Vec<&GameEntry> = entries
        .iter()
        .filter(|e| matches_query(e, q, &favorite_ids))
        .collect();
    sort_entries(&mut filtered, &q.sort);
    let total = filtered.len();
    let limit = if q.limit == 0 { 60 } else { q.limit.min(120) };
    let offset = q.offset.min(total);
    let end = (offset + limit).min(total);
    let items = filtered[offset..end]
        .iter()
        .map(|e| EntrySummary::from(*e))
        .collect();
    QueryResult {
        total,
        offset,
        limit,
        items,
        facets,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::parse_entry;
    use serde_json::json;

    fn entry(v: Value) -> GameEntry {
        parse_entry(&v).unwrap()
    }

    fn sample() -> Vec<GameEntry> {
        vec![
            entry(json!({
                "id": "ps5-sifu", "titleId": "PPSA05132", "title": "Sifu", "category": "PS5",
                "catalogSource": "blackbox", "catalogSourceName": "BlackBox Catalog",
                "genres": ["Action", "Fighting"], "description": "Kung fu à la française",
                "releaseDate": "2022-02-08", "rating": 4.06, "metacritic": 79, "sizeBytes": 8000000000u64,
                "hasUpdates": false, "links": [{"url": "https://archive.org/a/sifu.pkg", "type": "Base Game"}]
            })),
            entry(json!({
                "id": "ps5-sifu-alt", "titleId": "PPSA05132", "title": "SIFU", "category": "PS5",
                "catalogSource": "pippo", "catalogSourceName": "Pippo Catalog",
                "genres": ["Action"], "description": "Autre version", "sizeBytes": 0,
                "links": [{"url": "https://vikingfile.com/x", "type": "Base Game"}]
            })),
            entry(json!({
                "id": "ps3-cod", "titleId": "NPEB00113", "title": "Call of Duty Classic", "category": "PS3",
                "catalogSource": "nps-ps3-games", "catalogSourceName": "NoPayStation PS3 · Jeux",
                "npsType": "Jeu", "genres": ["Jeu"], "description": "Classique", "releaseDate": "2018-02-17",
                "sizeBytes": 987927856, "hasUpdates": false,
                "links": [{"url": "http://zeus.dl.playstation.net/x.pkg", "type": "Base Game"}]
            })),
            entry(json!({
                "id": "ps3-cod-dlc", "titleId": "NPEB00113", "title": "Call of Duty Classic DLC", "category": "PS3",
                "catalogSource": "nps-ps3-dlc", "catalogSourceName": "NoPayStation PS3 · DLC",
                "npsType": "DLC", "genres": ["DLC"], "description": "Contenu", "sizeBytes": 50000000,
                "hasUpdates": true, "icon": "https://images.unsplash.com/photo-1550745165-9bc0b252726f?q=80&w=400",
                "links": [{"url": "http://zeus.dl.playstation.net/dlc.pkg", "type": "DLC"}]
            })),
            entry(json!({
                "id": "psv-upd", "titleId": "PCSA00001", "title": "ModNation Racers", "category": "PSV",
                "catalogSource": "nps-psv-updates", "catalogSourceName": "NoPayStation PSV · Mises à jour",
                "npsType": "Mise à jour", "genres": ["Mise à jour"], "description": "Mise à jour",
                "sizeBytes": 86576176, "hasUpdates": true,
                "links": [{"url": "http://gs.ww.np.dl.playstation.net/x.pkg", "type": "Update"}]
            })),
        ]
    }

    #[test]
    fn recherche_titre_titleid_description_genre() {
        let entries = sample();
        let facets = build_facets(&entries);
        let run = |q: CatalogQuery| query_entries(&entries, &q, &[], facets.clone());
        assert_eq!(run(CatalogQuery { search: "sifu".into(), ..Default::default() }).total, 2);
        assert_eq!(run(CatalogQuery { search: "NPEB00113".into(), ..Default::default() }).total, 2);
        assert_eq!(run(CatalogQuery { search: "kung fu".into(), ..Default::default() }).total, 1);
        assert_eq!(run(CatalogQuery { search: "fighting".into(), ..Default::default() }).total, 1);
        assert_eq!(run(CatalogQuery { search: "inexistant".into(), ..Default::default() }).total, 0);
        // insensible à la casse et aux espaces
        assert_eq!(run(CatalogQuery { search: "  SIFU  ".into(), ..Default::default() }).total, 2);
    }

    #[test]
    fn filtres_categorie_source_type_et_genre() {
        let entries = sample();
        let facets = build_facets(&entries);
        let run = |q: CatalogQuery| query_entries(&entries, &q, &[], facets.clone());
        assert_eq!(run(CatalogQuery { category: Some("PS3".into()), ..Default::default() }).total, 2);
        assert_eq!(run(CatalogQuery { category: Some("ps3".into()), ..Default::default() }).total, 2);
        assert_eq!(run(CatalogQuery { source: Some("blackbox".into()), ..Default::default() }).total, 1);
        assert_eq!(run(CatalogQuery { nps_type: Some("DLC".into()), ..Default::default() }).total, 1);
        assert_eq!(run(CatalogQuery { nps_type: Some("Jeu".into()), ..Default::default() }).total, 1);
        assert_eq!(run(CatalogQuery { genre: Some("Action".into()), ..Default::default() }).total, 2);
        assert_eq!(
            run(CatalogQuery {
                category: Some("PS5".into()),
                source: Some("pippo".into()),
                genre: Some("action".into()),
                ..Default::default()
            })
            .total,
            1
        );
        // "all" et vide ne filtrent pas
        assert_eq!(run(CatalogQuery { category: Some("all".into()), source: Some("".into()), ..Default::default() }).total, 5);
    }

    #[test]
    fn favoris_et_pagination() {
        let entries = sample();
        let facets = build_facets(&entries);
        let favs = vec!["ps5-sifu".to_string(), "psv-upd".to_string()];
        let r = query_entries(&entries, &CatalogQuery { favorites_only: true, ..Default::default() }, &favs, facets.clone());
        assert_eq!(r.total, 2);
        assert!(r.items.iter().all(|i| favs.contains(&i.id)));
        let page = query_entries(&entries, &CatalogQuery { limit: 2, offset: 1, ..Default::default() }, &[], facets);
        assert_eq!(page.total, 5);
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.offset, 1);
    }

    #[test]
    fn tris_et_facettes() {
        let entries = sample();
        let facets = build_facets(&entries);
        let by_title = query_entries(&entries, &CatalogQuery { sort: "title-asc".into(), ..Default::default() }, &[], facets.clone());
        assert_eq!(by_title.items[0].title, "Call of Duty Classic");
        let by_size = query_entries(&entries, &CatalogQuery { sort: "size-desc".into(), ..Default::default() }, &[], facets.clone());
        assert_eq!(by_size.items[0].id, "ps5-sifu");
        let by_rating = query_entries(&entries, &CatalogQuery { sort: "rating-desc".into(), ..Default::default() }, &[], facets.clone());
        assert_eq!(by_rating.items[0].id, "ps5-sifu");
        let by_date = query_entries(&entries, &CatalogQuery::default(), &[], facets);
        assert_eq!(by_date.items[0].id, "ps5-sifu");
        assert!(by_date.items.last().unwrap().release_date.is_none());
        assert_eq!(by_date.items.last().unwrap().id, "ps5-sifu-alt");
        // Facettes : catégories, sources, types et genres comptés sur tout le catalogue chargé.
        assert!(by_date.facets.categories.iter().any(|f| f.value == "PS5" && f.count == 2));
        assert_eq!(by_date.facets.total_loaded, 5);
        assert!(by_date.facets.genres.iter().any(|f| f.value == "Action" && f.count == 2));
        assert_eq!(by_date.items[0].icon, None); // pas de jaquette dans les données
    }

    #[test]
    fn regroupement_par_titleid() {
        let mut entries = sample();
        // Le regroupement réel utilise l'index construit sur les entrées.
        let mut groups: Vec<GameEntry> = entries
            .iter()
            .filter(|e| e.title_id == "NPEB00113")
            .cloned()
            .collect();
        sort_group(&mut groups);
        assert_eq!(groups.len(), 2);
        assert_eq!(entry_kind(&groups[0]), EntryKind::Game);
        assert_eq!(entry_kind(&groups[1]), EntryKind::Dlc);
        assert_eq!(groups[1].icon, None);
        assert!(groups[1].icon_is_default);
        // l'index gère la casse
        entries[0].title_id = "ppsa05132".into();
        let idx = build_title_index(&entries);
        assert_eq!(idx.get("PPSA05132").map(|v| v.len()), Some(2));
    }

    #[test]
    fn update_info_compare_les_fichiers() {
        let mut inner = CatalogInner::default();
        inner.entries = sample();
        inner.manifest.mode = "light".into();
        inner.manifest.generated_at = Some("2027-01-01T00:00:00Z".into());
        inner.manifest.active_files = vec![LoadedFile { path: "export/catalogs/base-ps5.json".into(), bytes: 10, count: 3, label: Some("PS5".into()) }];
        inner.manifest.pieces = inner.manifest.active_files.clone();
        let remote = CatalogIndex {
            generated_at: Some("2027-01-02T00:00:00Z".into()),
            files: vec![
                CatalogFile { path: "export/catalogs/base-ps5.json".into(), kind: "catalog".into(), group: Some("base".into()), bytes: Some(12), count: Some(3), ..Default::default() },
                CatalogFile { path: "export/catalogs/base-ps4.json".into(), kind: "catalog".into(), group: Some("base".into()), bytes: Some(4), count: Some(1), ..Default::default() },
            ],
            ..Default::default()
        };
        let info = CatalogService::compute_update(&inner, &remote);
        assert!(info.available);
        assert!(info.index_changed);
        assert_eq!(info.changed_files.len(), 2);
        assert!(info.changed_files.iter().any(|c| c.path.ends_with("base-ps5.json") && c.change == "changed"));
        assert!(info.changed_files.iter().any(|c| c.path.ends_with("base-ps4.json") && c.change == "new"));

        // Rien n'a changé : aucune mise à jour.
        let same = CatalogIndex { generated_at: Some("2027-01-01T00:00:00Z".into()), files: vec![CatalogFile { path: "export/catalogs/base-ps5.json".into(), kind: "catalog".into(), group: Some("base".into()), bytes: Some(10), count: Some(3), ..Default::default() }], ..Default::default() };
        let info2 = CatalogService::compute_update(&inner, &same);
        assert!(!info2.available);
    }
}
