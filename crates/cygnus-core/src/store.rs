//! Stockage local : réglages et favoris, conservés entre deux lancements.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use url::Url;

pub const DEFAULT_CATALOG_URL: &str =
    "https://nexgen999.github.io/evoX-CoreOS_Pegasus-Store/export/";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Dossier où sont enregistrés les fichiers téléchargés.
    pub dest_dir: String,
    /// Nombre de téléchargements simultanés (1 à 6).
    pub max_concurrent: usize,
    /// Téléchargement segmenté quand l'hôte le permet.
    pub segmented: bool,
    /// Base de l'export du store (se termine par `/`).
    pub catalog_base_url: String,
    /// Langue de l'interface (`auto`, `fr`, `en`, ...).
    pub language: String,
    /// Met à jour le catalogue au démarrage.
    pub auto_update_catalog: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dest_dir: default_download_dir().to_string_lossy().to_string(),
            max_concurrent: 2,
            segmented: true,
            catalog_base_url: DEFAULT_CATALOG_URL.to_string(),
            language: "auto".to_string(),
            auto_update_catalog: true,
        }
    }
}

impl Settings {
    pub fn clamped(mut self) -> Self {
        self.max_concurrent = self.max_concurrent.clamp(1, 6);
        self.catalog_base_url = normalize_base_url(&self.catalog_base_url)
            .unwrap_or_else(|| DEFAULT_CATALOG_URL.to_string());
        if self.dest_dir.trim().is_empty() {
            self.dest_dir = default_download_dir().to_string_lossy().to_string();
        }
        if self.language.trim().is_empty() {
            self.language = "auto".to_string();
        }
        self
    }
}

pub fn default_download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Cygnus-Loader")
}

fn expand_tilde(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed == "~" {
        return dirs::home_dir()
            .map(|h| h.to_string_lossy().to_string())
            .unwrap_or_else(|| trimmed.to_string());
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest).to_string_lossy().to_string();
        }
    }
    trimmed.to_string()
}

pub fn normalize_base_url(raw: &str) -> Option<String> {
    let mut value = raw.trim().to_string();
    if value.is_empty() {
        return None;
    }
    if !value.ends_with('/') {
        value.push('/');
    }
    let url = Url::parse(&value).ok()?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return None;
    }
    Some(value)
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PersistedStore {
    pub settings: Settings,
    pub favorites: Vec<String>,
}

/// Fichier `store.json` : réglages + favoris.
pub struct AppStore {
    path: PathBuf,
    inner: RwLock<PersistedStore>,
}

impl AppStore {
    pub fn open(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let mut persisted = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<PersistedStore>(&text).ok())
            .unwrap_or_default();
        persisted.settings = persisted.settings.clamped();
        let mut seen = std::collections::HashSet::new();
        persisted.favorites.retain(|id| !id.is_empty() && seen.insert(id.clone()));
        Self {
            path,
            inner: RwLock::new(persisted),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn settings(&self) -> Settings {
        self.inner.read().map(|g| g.settings.clone()).unwrap_or_default()
    }

    pub fn favorites(&self) -> Vec<String> {
        self.inner
            .read()
            .map(|g| g.favorites.clone())
            .unwrap_or_default()
    }

    pub fn is_favorite(&self, id: &str) -> bool {
        self.inner
            .read()
            .map(|g| g.favorites.iter().any(|f| f == id))
            .unwrap_or(false)
    }

    /// Applique un patch partiel de réglages (clés camelCase).
    /// Les clés inconnues sont ignorées ; une valeur invalide renvoie une erreur.
    pub fn update_settings(&self, patch: &Value) -> Result<Settings, String> {
        let Some(obj) = patch.as_object() else {
            return Err("Objet de réglages attendu.".to_string());
        };
        let mut next = self.settings();

        if let Some(v) = obj.get("destDir") {
            let raw = v.as_str().ok_or_else(|| "Dossier de destination invalide.".to_string())?;
            let expanded = expand_tilde(raw);
            if expanded.is_empty() {
                return Err("Le dossier de destination ne peut pas être vide.".to_string());
            }
            let path = PathBuf::from(&expanded);
            fs::create_dir_all(&path)
                .map_err(|e| format!("Impossible de créer le dossier de destination : {e}"))?;
            if !path.is_dir() {
                return Err("Le chemin de destination n'est pas un dossier.".to_string());
            }
            next.dest_dir = expanded;
        }
        if let Some(v) = obj.get("maxConcurrent") {
            let n = v
                .as_u64()
                .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
                .ok_or_else(|| "Nombre de téléchargements simultanés invalide.".to_string())?;
            next.max_concurrent = (n as usize).clamp(1, 6);
        }
        if let Some(v) = obj.get("segmented") {
            next.segmented = v
                .as_bool()
                .ok_or_else(|| "Valeur booléenne attendue pour le mode segmenté.".to_string())?;
        }
        if let Some(v) = obj.get("catalogBaseUrl") {
            let raw = v.as_str().ok_or_else(|| "Adresse du catalogue invalide.".to_string())?;
            next.catalog_base_url = normalize_base_url(raw)
                .ok_or_else(|| "Adresse du catalogue invalide (http:// ou https:// attendu).".to_string())?;
        }
        if let Some(v) = obj.get("language") {
            let raw = v.as_str().ok_or_else(|| "Langue invalide.".to_string())?;
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.len() > 16 {
                return Err("Langue invalide.".to_string());
            }
            next.language = trimmed.to_string();
        }
        if let Some(v) = obj.get("autoUpdateCatalog") {
            next.auto_update_catalog = v
                .as_bool()
                .ok_or_else(|| "Valeur booléenne attendue pour la mise à jour automatique.".to_string())?;
        }

        next = next.clamped();
        {
            let mut guard = self
                .inner
                .write()
                .map_err(|_| "Stockage local indisponible.".to_string())?;
            guard.settings = next.clone();
        }
        self.save().map_err(|e| format!("Écriture des réglages impossible : {e}"))?;
        Ok(next)
    }

    /// Ajoute ou retire un favori. Renvoie la liste complète des favoris.
    pub fn toggle_favorite(&self, id: &str) -> Result<Vec<String>, String> {
        let id = id.trim();
        if id.is_empty() {
            return Err("Identifiant de favori vide.".to_string());
        }
        if id.len() > 400 {
            return Err("Identifiant de favori trop long.".to_string());
        }
        let favorites = {
            let mut guard = self
                .inner
                .write()
                .map_err(|_| "Stockage local indisponible.".to_string())?;
            if let Some(pos) = guard.favorites.iter().position(|f| f == id) {
                guard.favorites.remove(pos);
            } else {
                guard.favorites.insert(0, id.to_string());
                guard.favorites.truncate(5000);
            }
            guard.favorites.clone()
        };
        self.save().map_err(|e| format!("Écriture des favoris impossible : {e}"))?;
        Ok(favorites)
    }

    pub fn save(&self) -> std::io::Result<()> {
        let data = {
            let guard = self
                .inner
                .read()
                .map_err(|_| std::io::Error::other("verrou empoisonné"))?;
            serde_json::to_vec_pretty(&*guard).map_err(std::io::Error::other)?
        };
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, data)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reglages_et_favoris_persistent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config/store.json");
        let store = AppStore::open(&path);
        let dest = dir.path().join("jeux");
        let s = store
            .update_settings(&json!({"destDir": dest.to_string_lossy(), "maxConcurrent": 99, "segmented": false, "cleInconnue": 1}))
            .unwrap();
        assert_eq!(s.max_concurrent, 6);
        assert!(!s.segmented);
        assert_eq!(s.dest_dir, dest.to_string_lossy());
        let favs = store.toggle_favorite("jeu-1").unwrap();
        assert_eq!(favs, vec!["jeu-1"]);
        store.toggle_favorite("jeu-2").unwrap();
        assert!(store.is_favorite("jeu-1"));

        let reopened = AppStore::open(&path);
        assert!(reopened.is_favorite("jeu-1"));
        assert!(reopened.is_favorite("jeu-2"));
        assert_eq!(reopened.settings().max_concurrent, 6);
        assert!(!reopened.settings().segmented);

        let favs = reopened.toggle_favorite("jeu-1").unwrap();
        assert_eq!(favs, vec!["jeu-2"]);
        assert!(!reopened.is_favorite("jeu-1"));
    }

    #[test]
    fn valeurs_invalides_refusees() {
        let dir = tempfile::tempdir().unwrap();
        let store = AppStore::open(dir.path().join("store.json"));
        assert!(store.update_settings(&json!({"catalogBaseUrl": "ftp://x"})).is_err());
        assert!(store.update_settings(&json!({"maxConcurrent": "beaucoup"})).is_err());
        assert!(store.update_settings(&json!({"segmented": "peut-etre"})).is_err());
        assert!(store.toggle_favorite("  ").is_err());
        let s = store.update_settings(&json!({"catalogBaseUrl": "https://exemple.org/export"})).unwrap();
        assert_eq!(s.catalog_base_url, "https://exemple.org/export/");
    }
}
