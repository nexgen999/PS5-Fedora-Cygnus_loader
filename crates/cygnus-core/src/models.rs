//! Modèles de l'export et lecture tolérante du JSON.
//!
//! L'export du store peut ajouter des champs, en retirer et introduire de
//! nouveaux catalogues. Toute la lecture passe par `serde_json::Value` : un
//! champ absent, un type inattendu ou une source inconnue ne fait jamais
//! échouer le chargement.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use url::Url;

pub const DEFAULT_COVER_PREFIX: &str = "https://images.unsplash.com/photo-1550745165-9bc0b252726f";

/// Jaquette par défaut du store (image Unsplash générique).
pub fn is_default_cover_url(url: &str) -> bool {
    url.trim().starts_with(DEFAULT_COVER_PREFIX)
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DownloadLink {
    pub name: String,
    pub url: String,
    #[serde(rename = "type")]
    pub link_type: String,
    pub size: Option<String>,
    pub version: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct GameEntry {
    pub id: String,
    pub title_id: String,
    pub title: String,
    pub normalized_title: String,
    pub category: String,
    pub catalog_source: String,
    pub catalog_source_name: String,
    pub version: String,
    pub size: String,
    pub size_bytes: u64,
    pub release_date: Option<String>,
    pub genres: Vec<String>,
    /// URL de jaquette utilisable. `None` si absente ou jaquette par défaut.
    pub icon: Option<String>,
    pub icon_source: Option<String>,
    pub banner: Option<String>,
    pub screenshots: Vec<String>,
    pub description: String,
    pub links: Vec<DownloadLink>,
    pub has_updates: bool,
    pub rating: Option<f64>,
    pub metacritic: Option<f64>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub tags: Vec<String>,
    pub nps_type: Option<String>,
    pub rap: Option<String>,
    pub icon_is_default: bool,
}

/// Type fonctionnel d'une entrée : jeu, DLC, mise à jour ou autre.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Game,
    Dlc,
    Update,
    #[default]
    Other,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogFile {
    pub path: String,
    pub kind: String,
    pub format: Option<String>,
    pub compressed: bool,
    pub group: Option<String>,
    pub platform: Option<String>,
    #[serde(rename = "type")]
    pub file_type: Option<String>,
    pub label: Option<String>,
    pub count: Option<u64>,
    pub bytes: Option<u64>,
    pub uncompressed_bytes: Option<u64>,
}

impl CatalogFile {
    pub fn is_base_catalog(&self) -> bool {
        self.kind == "catalog"
            && self
                .group
                .as_deref()
                .map(|g| g.eq_ignore_ascii_case("base"))
                .unwrap_or(false)
    }

    pub fn is_catalog_piece(&self) -> bool {
        self.kind == "catalog"
    }

    pub fn is_full_gzip(&self) -> bool {
        self.kind == "full"
            && (self.compressed || self.format.as_deref() == Some("json.gz"))
            && self.path.ends_with(".gz")
    }

    pub fn is_full_json(&self) -> bool {
        self.kind == "full" && self.path.ends_with(".json")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogIndex {
    pub schema_version: Option<u64>,
    pub generated_at: Option<String>,
    pub description: Option<String>,
    pub totals: Value,
    pub categories: Vec<String>,
    pub platforms: Vec<String>,
    pub nps_types: Vec<String>,
    pub counts: Value,
    pub files: Vec<CatalogFile>,
}

impl CatalogIndex {
    pub fn total_entries(&self) -> Option<u64> {
        self.totals.get("entries").and_then(as_u64)
    }
    pub fn main_entries(&self) -> Option<u64> {
        self.totals.get("mainEntries").and_then(as_u64)
    }
    pub fn nps_entries(&self) -> Option<u64> {
        self.totals.get("npsEntries").and_then(as_u64)
    }
    pub fn files_count(&self) -> u64 {
        self.totals
            .get("files")
            .and_then(as_u64)
            .unwrap_or(self.files.len() as u64)
    }
    pub fn by_category(&self) -> BTreeCounts {
        count_map(self.counts.get("byCategory"))
    }
    pub fn by_source(&self) -> BTreeCounts {
        count_map(self.counts.get("byCatalogSource"))
    }
    pub fn by_nps_type(&self) -> BTreeCounts {
        count_map(self.counts.get("byNpsType"))
    }
}

pub type BTreeCounts = std::collections::BTreeMap<String, u64>;

fn count_map(value: Option<&Value>) -> BTreeCounts {
    let mut out = BTreeCounts::new();
    if let Some(obj) = value.and_then(|v| v.as_object()) {
        for (key, val) in obj {
            if let Some(n) = as_u64(val) {
                out.insert(key.clone(), n);
            }
        }
    }
    out
}

/// Lit `index.json` sans jamais échouer sur un champ absent ou inconnu.
pub fn parse_index(value: &Value) -> CatalogIndex {
    let mut index = CatalogIndex::default();
    let Some(obj) = value.as_object() else {
        return index;
    };
    index.schema_version = obj.get("schemaVersion").and_then(as_u64);
    index.generated_at = obj
        .get("generatedAt")
        .and_then(as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    index.description = obj.get("description").and_then(as_str).map(str::to_string);
    index.totals = obj.get("totals").cloned().unwrap_or(Value::Null);
    index.counts = obj.get("counts").cloned().unwrap_or(Value::Null);
    index.categories = string_list(obj.get("categories"));
    index.platforms = string_list(obj.get("platforms"));
    index.nps_types = string_list(obj.get("npsTypes"));
    index.files = obj
        .get("files")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(parse_catalog_file)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    index
}

fn parse_catalog_file(value: &Value) -> Option<CatalogFile> {
    let obj = value.as_object()?;
    let path = obj
        .get("path")
        .and_then(as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    Some(CatalogFile {
        path,
        kind: obj
            .get("kind")
            .and_then(as_str)
            .unwrap_or("catalog")
            .to_string(),
        format: obj.get("format").and_then(as_str).map(str::to_string),
        compressed: as_bool(obj.get("compressed")).unwrap_or(false),
        group: obj.get("group").and_then(as_str).map(str::to_string),
        platform: obj.get("platform").and_then(as_str).map(str::to_string),
        file_type: obj.get("type").and_then(as_str).map(str::to_string),
        label: obj.get("label").and_then(as_str).map(str::to_string),
        count: obj.get("count").and_then(as_u64),
        bytes: obj.get("bytes").and_then(as_u64),
        uncompressed_bytes: obj.get("uncompressedBytes").and_then(as_u64),
    })
}

/// Lit un tableau d'entrées. Les éléments non-objet sont ignorés.
/// Les identifiants manquants ou dupliqués reçoivent un identifiant stable.
pub fn parse_entries(value: &Value, fallback_prefix: &str) -> Vec<GameEntry> {
    let Some(arr) = value.as_array() else {
        return Vec::new();
    };
    let mut entries = Vec::with_capacity(arr.len());
    let mut seen: HashSet<String> = HashSet::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        if !item.is_object() {
            continue;
        }
        let mut entry = parse_entry(item).unwrap_or_default();
        if entry.id.trim().is_empty() {
            let base = format!(
                "{}-{}-{}-{}",
                fallback_prefix,
                sanitize_id(&entry.catalog_source),
                sanitize_id(&entry.title_id),
                slug_id(&entry.title)
            );
            entry.id = base;
        }
        if !seen.insert(entry.id.clone()) {
            let mut n = 2usize;
            loop {
                let candidate = format!("{}-{}", entry.id, n);
                if seen.insert(candidate.clone()) {
                    entry.id = candidate;
                    break;
                }
                n += 1;
            }
        }
        let _ = idx;
        entries.push(entry);
    }
    entries
}

fn sanitize_id(value: &str) -> String {
    let out: String = value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(40)
        .collect();
    if out.is_empty() {
        "x".to_string()
    } else {
        out
    }
}

fn slug_id(value: &str) -> String {
    let out: String = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "entry".to_string()
    } else {
        out.chars().take(48).collect()
    }
}

/// Lit une entrée. Renvoie `None` seulement si la valeur n'est pas un objet.
pub fn parse_entry(value: &Value) -> Option<GameEntry> {
    let obj = value.as_object()?;
    let title = str_field(obj, "title")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Sans titre".to_string());
    let title_id = str_field(obj, "titleId")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "N/A".to_string());
    let catalog_source = str_field(obj, "catalogSource")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "inconnu".to_string());
    let catalog_source_name = str_field(obj, "catalogSourceName")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| catalog_source.clone());
    let category = str_field(obj, "category")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Inconnu".to_string());
    let normalized_title = str_field(obj, "normalizedTitle")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| title.clone());

    let raw_icon = str_field(obj, "icon");
    let icon_is_default = raw_icon
        .as_deref()
        .map(is_default_cover_url)
        .unwrap_or(false);
    let icon = raw_icon
        .clone()
        .filter(|u| is_http_url(u) && !is_default_cover_url(u));
    let banner = str_field(obj, "banner").filter(|u| is_http_url(u) && !is_default_cover_url(u));
    let screenshots = string_list(obj.get("screenshots"))
        .into_iter()
        .filter(|u| is_http_url(u) && !is_default_cover_url(u))
        .take(16)
        .collect();

    let mut links: Vec<DownloadLink> = Vec::new();
    match obj.get("links") {
        Some(Value::Array(arr)) => {
            for item in arr {
                if let Some(link) = parse_link(item) {
                    links.push(link);
                }
            }
        }
        Some(Value::String(url)) => {
            if let Some(link) = parse_link(&Value::String(url.clone())) {
                links.push(link);
            }
        }
        _ => {}
    }

    let genres = string_list(obj.get("genres"));
    let nps_type = str_field(obj, "npsType")
        .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("n/a"));

    Some(GameEntry {
        id: str_field(obj, "id").unwrap_or_default(),
        title_id,
        title,
        normalized_title,
        category,
        catalog_source,
        catalog_source_name,
        version: str_field(obj, "version").unwrap_or_default(),
        size: str_field(obj, "size").unwrap_or_default(),
        size_bytes: obj.get("sizeBytes").and_then(as_u64).unwrap_or(0),
        release_date: str_field(obj, "releaseDate").filter(|s| !s.trim().is_empty()),
        genres,
        icon,
        icon_source: str_field(obj, "iconSource").filter(|s| !s.trim().is_empty()),
        banner,
        screenshots,
        description: str_field(obj, "description").unwrap_or_default(),
        links,
        has_updates: as_bool(obj.get("hasUpdates")).unwrap_or(false),
        rating: obj.get("rating").and_then(as_f64),
        metacritic: obj.get("metacritic").and_then(as_f64),
        developers: string_list(obj.get("developers")),
        publishers: string_list(obj.get("publishers")),
        tags: string_list(obj.get("tags")),
        nps_type,
        rap: str_field(obj, "rap").filter(|s| !s.trim().is_empty()),
        icon_is_default,
    })
}

fn parse_link(value: &Value) -> Option<DownloadLink> {
    match value {
        Value::String(raw) => {
            let url = raw.trim();
            if !is_http_url(url) {
                return None;
            }
            Some(DownloadLink {
                name: "Lien".to_string(),
                url: url.to_string(),
                link_type: "Fichier".to_string(),
                size: None,
                version: None,
            })
        }
        Value::Object(obj) => {
            let url = str_field(obj, "url")?.trim().to_string();
            if !is_http_url(&url) {
                return None;
            }
            Some(DownloadLink {
                name: str_field(obj, "name")
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "Lien".to_string()),
                url,
                link_type: str_field(obj, "type")
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "Fichier".to_string()),
                size: str_field(obj, "size").filter(|s| !s.trim().is_empty()),
                version: str_field(obj, "version").filter(|s| !s.trim().is_empty()),
            })
        }
        _ => None,
    }
}

/// Classe une entrée en jeu, DLC ou mise à jour.
pub fn entry_kind(entry: &GameEntry) -> EntryKind {
    if let Some(nps) = entry.nps_type.as_deref() {
        let n = normalize_token(nps);
        if n == "dlc" || n.contains("contenu") {
            return EntryKind::Dlc;
        }
        if n.contains("mise a jour") || n == "mise-a-jour" || n == "update" || n == "patch" {
            return EntryKind::Update;
        }
        if n == "jeu" || n == "game" || n == "base game" {
            return EntryKind::Game;
        }
    }

    let link_types: Vec<String> = entry
        .links
        .iter()
        .map(|l| normalize_token(&l.link_type))
        .collect();
    let genre_types: Vec<String> = entry.genres.iter().map(|g| normalize_token(g)).collect();
    let has_link = |needle: &str| link_types.iter().any(|t| t.as_str() == needle);
    let all_links_are = |needle: &str| {
        !link_types.is_empty() && link_types.iter().all(|t| t.as_str() == needle || t.is_empty())
    };

    if all_links_are("dlc") {
        return EntryKind::Dlc;
    }
    if all_links_are("update") || all_links_are("mise a jour") {
        return EntryKind::Update;
    }
    if link_types.is_empty() {
        if genre_types.iter().any(|g| g.as_str() == "dlc") {
            return EntryKind::Dlc;
        }
        if genre_types.iter().any(|g| g.as_str() == "mise a jour" || g.as_str() == "update") {
            return EntryKind::Update;
        }
    }
    if has_link("base game")
        || has_link("mirror")
        || has_link("fichier")
        || has_link("homebrew")
        || has_link("backport")
        || !link_types.is_empty()
    {
        return EntryKind::Game;
    }
    if entry.has_updates {
        return EntryKind::Game;
    }
    EntryKind::Other
}

fn normalize_token(value: &str) -> String {
    // Retire les accents pour comparer « mise à jour » et « mise a jour ».
    let folded: String = value
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            other => other,
        })
        .collect();
    folded
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn is_http_url(value: &str) -> bool {
    match Url::parse(value.trim()) {
        Ok(url) => matches!(url.scheme(), "http" | "https") && url.host_str().is_some(),
        Err(_) => false,
    }
}

fn as_str(value: &Value) -> Option<&str> {
    value.as_str()
}
fn as_u64(value: &Value) -> Option<u64> {
    match value {
        Value::Number(n) => n
            .as_u64()
            .or_else(|| n.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64)),
        Value::String(s) => s.trim().parse::<u64>().ok().or_else(|| {
            s.trim()
                .parse::<f64>()
                .ok()
                .filter(|f| *f >= 0.0)
                .map(|f| f as u64)
        }),
        _ => None,
    }
}
fn as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}
fn as_bool(value: Option<&Value>) -> Option<bool> {
    match value? {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match s.trim().to_lowercase().as_str() {
            "true" | "1" | "yes" | "oui" => Some(true),
            "false" | "0" | "no" | "non" => Some(false),
            _ => None,
        },
        Value::Number(n) => Some(n.as_i64().unwrap_or(0) != 0),
        _ => None,
    }
}
fn str_field(obj: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    match obj.get(key)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}
fn string_list(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| match v {
                Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .collect(),
        Some(Value::String(s)) if !s.trim().is_empty() => vec![s.trim().to_string()],
        _ => Vec::new(),
    }
}

/// Regroupe les entrées par titleId (sans tenir compte de la casse).
/// Les titleId vides ou `N/A` ne sont pas regroupés.
pub fn group_key(entry: &GameEntry) -> Option<String> {
    let t = entry.title_id.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("n/a") {
        None
    } else {
        Some(t.to_uppercase())
    }
}

/// Index simple pour retrouver les entrées d'un titleId.
pub fn build_title_index(entries: &[GameEntry]) -> HashMap<String, Vec<usize>> {
    let mut map: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, entry) in entries.iter().enumerate() {
        if let Some(key) = group_key(entry) {
            map.entry(key).or_default().push(idx);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn champs_absents_et_inconnus_sont_toleres() {
        let v = json!({
            "id": "x-1", "title": "Jeu test", "champInconnu": {"a": 1},
            "catalogSource": "source-du-futur", "genres": "Action",
            "sizeBytes": "1234", "hasUpdates": "true",
            "links": [{"url": "https://example.org/a.pkg", "type": "Base Game"}, "https://example.org/b.pkg", {"url": "ftp://bad"}],
            "screenshots": ["https://example.org/s.jpg", 42, "pas une url"]
        });
        let e = parse_entry(&v).unwrap();
        assert_eq!(e.title, "Jeu test");
        assert_eq!(e.catalog_source, "source-du-futur");
        assert_eq!(e.catalog_source_name, "source-du-futur");
        assert_eq!(e.genres, vec!["Action"]);
        assert_eq!(e.size_bytes, 1234);
        assert!(e.has_updates);
        assert_eq!(e.links.len(), 2);
        assert_eq!(e.screenshots, vec!["https://example.org/s.jpg"]);
        assert_eq!(e.title_id, "N/A");
        assert_eq!(entry_kind(&e), EntryKind::Game);
    }

    #[test]
    fn jaquette_unsplash_devient_none() {
        let v = json!({
            "id": "x", "title": "Sans jaquette", "titleId": "PPSA00001",
            "icon": "https://images.unsplash.com/photo-1550745165-9bc0b252726f?q=80&w=400"
        });
        let e = parse_entry(&v).unwrap();
        assert!(e.icon.is_none());
        assert!(e.icon_is_default);
    }

    #[test]
    fn elements_non_objet_et_ids_dupliques() {
        let arr = json!([
            12,
            {"title": "Alpha", "catalogSource": "x", "titleId": "T1"},
            {"title": "Alpha", "catalogSource": "x", "titleId": "T1"},
            {"id": "meme-id", "title": "Un"},
            {"id": "meme-id", "title": "Deux"}
        ]);
        let entries = parse_entries(&arr, "test");
        assert_eq!(entries.len(), 4);
        let ids: HashSet<&str> = entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn classement_dlc_et_mise_a_jour() {
        let dlc = parse_entry(&json!({"id":"d","title":"DLC","npsType":"DLC","links":[]})).unwrap();
        assert_eq!(entry_kind(&dlc), EntryKind::Dlc);
        let maj = parse_entry(&json!({"id":"m","title":"Maj","npsType":"Mise à jour","links":[]})).unwrap();
        assert_eq!(entry_kind(&maj), EntryKind::Update);
        let update_link = parse_entry(&json!({"id":"u","title":"Maj","links":[{"url":"https://e.org/a.pkg","type":"Update"}]})).unwrap();
        assert_eq!(entry_kind(&update_link), EntryKind::Update);
        let deluxe = parse_entry(&json!({"id":"g","title":"Deluxe","links":[{"url":"https://e.org/a.pkg","type":"DLC"},{"url":"https://e.org/b.pkg","type":"Base Game"}]})).unwrap();
        assert_eq!(entry_kind(&deluxe), EntryKind::Game);
    }

    #[test]
    fn index_tolere_champs_absents() {
        let idx = parse_index(&json!({
            "generatedAt": "2027-01-01T00:00:00Z",
            "totals": {"entries": "10", "mainEntries": 4},
            "counts": {"byCategory": {"PS5": 5}, "byCatalogSource": {"blackbox": 3}},
            "files": [{"path": "export/catalogs/base-ps5.json", "kind": "catalog", "group": "base", "bytes": 10, "inconnu": true}, {"kind": "catalog"}]
        }));
        assert_eq!(idx.total_entries(), Some(10));
        assert_eq!(idx.files.len(), 1);
        assert!(idx.files[0].is_base_catalog());
        assert_eq!(idx.by_category().get("PS5"), Some(&5));
    }
}
