//! Hôtes de téléchargement en plugins.
//!
//! Chaque hôte vit dans son propre fichier et implémente `HostPlugin`.
//! Le gestionnaire de téléchargements ne connaît que le trait et le registre :
//! ajouter ou modifier un plugin ne touche pas au cœur.

pub mod archive_org;
pub mod generic;
pub mod github_raw;
pub mod gs_playstation;
mod playstation_common;
pub mod registry;
pub mod zeus_playstation;

pub use registry::HostRegistry;

use async_trait::async_trait;
use percent_encoding::percent_decode_str;
use reqwest::header::{
    ACCEPT, ACCEPT_ENCODING, ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE,
    CONTENT_TYPE, RANGE, USER_AGENT,
};
use reqwest::{Client, Method, RequestBuilder, Response};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;
use thiserror::Error;
use url::Url;

pub const DEFAULT_USER_AGENT: &str =
    "CygnusLoader/0.0.1 (+https://github.com/nexgen999/PS5-Fedora-Cygnus_loader)";
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Error)]
pub enum HostError {
    #[error("Adresse invalide : {0}")]
    InvalidUrl(String),
    #[error("Erreur réseau : {0}")]
    Network(String),
    #[error("{message}")]
    Http { status: u16, message: String },
    #[error("Vérification impossible : {0}")]
    Verify(String),
}

impl HostError {
    pub fn is_transient(&self) -> bool {
        match self {
            HostError::Network(_) => true,
            HostError::Http { status, .. } => *status == 408 || *status == 425 || *status == 429 || *status >= 500,
            _ => false,
        }
    }
    pub fn message(&self) -> String {
        self.to_string()
    }
}

/// Plage d'octets demandée. `Inclusive` est utilisée pour les segments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeSpec {
    /// `bytes=<start>-`
    From(u64),
    /// `bytes=<start>-<end>` (bornes incluses)
    Inclusive(u64, u64),
}

impl RangeSpec {
    pub fn header_value(&self) -> String {
        match self {
            RangeSpec::From(start) => format!("bytes={start}-"),
            RangeSpec::Inclusive(start, end) => format!("bytes={start}-{end}"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct HostProbe {
    pub plugin: String,
    pub display_name: String,
    pub final_url: String,
    pub status: u16,
    pub content_length: Option<u64>,
    pub accept_ranges: bool,
    pub filename: Option<String>,
    pub content_type: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    pub ok: bool,
    pub size: u64,
    pub message: String,
    pub warning: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub generic: bool,
}

/// Interface commune à tous les hôtes.
#[async_trait]
pub trait HostPlugin: Send + Sync {
    /// Identifiant stable du plugin (ex. `archive_org`).
    fn id(&self) -> &'static str;
    /// Nom lisible affiché dans l'interface.
    fn display_name(&self) -> &'static str;
    /// Description courte (documentation / réglages).
    fn description(&self) -> &'static str {
        ""
    }
    /// Vrai si l'URL appartient à cet hôte (domaine ou motif d'URL).
    fn matches(&self, url: &Url) -> bool;
    /// En-têtes propres à l'hôte.
    fn headers(&self, url: &Url) -> Vec<(String, String)> {
        base_headers(url)
    }
    /// Prépare une requête (méthode, en-têtes, plage éventuelle).
    fn prepare_request(
        &self,
        client: &Client,
        url: &Url,
        method: Method,
        range: Option<RangeSpec>,
    ) -> RequestBuilder {
        let mut builder = client.request(method, url.clone());
        for (key, value) in self.headers(url) {
            builder = builder.header(key, value);
        }
        if let Some(range) = range {
            builder = builder.header(RANGE, range.header_value());
        }
        builder
    }
    /// Interroge l'hôte : taille, support des plages, nom de fichier.
    async fn probe(&self, client: &Client, url: &Url) -> Result<HostProbe, HostError> {
        default_probe(self, client, url).await
    }
    /// Le plugin autorise-t-il le téléchargement segmenté pour cette URL ?
    fn supports_segmented(&self, _url: &Url, probe: &HostProbe) -> bool {
        probe.accept_ranges && probe.content_length.unwrap_or(0) > 0
    }
    /// Vérifie le fichier téléchargé (taille, contenu propre à l'hôte).
    async fn verify(
        &self,
        path: &Path,
        expected_size: Option<u64>,
    ) -> Result<Verification, HostError> {
        default_verify(path, expected_size)
    }
    /// Transforme une erreur HTTP en message clair pour l'utilisateur.
    fn explain_error(&self, status: Option<u16>, detail: &str) -> String {
        default_explain_error(status, detail)
    }
}

/// En-têtes communs. `Accept-Encoding: identity` évite de fausser la taille
/// des fichiers binaires pendant les téléchargements.
pub fn base_headers(url: &Url) -> Vec<(String, String)> {
    vec![
        (USER_AGENT.to_string(), DEFAULT_USER_AGENT.to_string()),
        (ACCEPT.to_string(), "*/*".to_string()),
        (ACCEPT_ENCODING.to_string(), "identity".to_string()),
        ("Referer".to_string(), format!("{}://{}/", url.scheme(), url.host_str().unwrap_or(""))),
    ]
}

pub fn header_value(resp: &Response, name: reqwest::header::HeaderName) -> Option<String> {
    resp.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn header_of(resp: &Response, name: &str) -> Option<String> {
    resp.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn parse_content_length(resp: &Response) -> Option<u64> {
    header_of(resp, CONTENT_LENGTH.as_str()).and_then(|v| v.parse::<u64>().ok())
}

fn parse_content_range_total(resp: &Response) -> Option<u64> {
    let raw = header_of(resp, CONTENT_RANGE.as_str())?;
    let total = raw.rsplit('/').next()?.trim();
    if total == "*" {
        return None;
    }
    total.parse::<u64>().ok()
}

fn parse_filename(resp: &Response) -> Option<String> {
    let raw = header_of(resp, CONTENT_DISPOSITION.as_str())?;
    // filename*=UTF-8''nom%20fichier.pkg
    for part in raw.split(';').map(str::trim) {
        let lower = part.to_lowercase();
        if let Some(rest) = lower.strip_prefix("filename*=") {
            let _ = rest;
            let value = part.split_once('=').map(|(_, v)| v.trim()).unwrap_or("");
            let encoded = value
                .split_once("''")
                .map(|(_, v)| v)
                .unwrap_or(value)
                .trim_matches('"');
            let decoded = percent_decode_str(encoded).decode_utf8_lossy().to_string();
            if !decoded.trim().is_empty() {
                return Some(decoded.trim().to_string());
            }
        }
    }
    for part in raw.split(';').map(str::trim) {
        if let Some((key, value)) = part.split_once('=') {
            if key.trim().eq_ignore_ascii_case("filename") {
                let decoded = percent_decode_str(value.trim().trim_matches('"'))
                    .decode_utf8_lossy()
                    .to_string();
                if !decoded.trim().is_empty() {
                    return Some(decoded.trim().to_string());
                }
            }
        }
    }
    None
}

fn probe_from_response<P: HostPlugin + ?Sized>(plugin: &P, resp: Response, ranged: bool) -> HostProbe {
    let status = resp.status().as_u16();
    let accept_ranges = header_of(&resp, ACCEPT_RANGES.as_str())
        .map(|v| v.to_lowercase().contains("bytes"))
        .unwrap_or(false)
        || status == 206;
    let (content_length, filename, content_type) = if ranged {
        let total = parse_content_range_total(&resp).or_else(|| {
            if status == 200 {
                parse_content_length(&resp)
            } else {
                None
            }
        });
        (total, parse_filename(&resp), header_value(&resp, CONTENT_TYPE))
    } else {
        (
            parse_content_length(&resp),
            parse_filename(&resp),
            header_value(&resp, CONTENT_TYPE),
        )
    };
    HostProbe {
        plugin: plugin.id().to_string(),
        display_name: plugin.display_name().to_string(),
        final_url: resp.url().to_string(),
        status,
        content_length,
        accept_ranges,
        filename,
        content_type,
    }
}

/// Implémentation par défaut : HEAD puis repli GET `Range: bytes=0-0`.
pub async fn default_probe<P: HostPlugin + ?Sized>(
    plugin: &P,
    client: &Client,
    url: &Url,
) -> Result<HostProbe, HostError> {
    let head_result = plugin
        .prepare_request(client, url, Method::HEAD, None)
        .send()
        .await;

    let mut last_status: Option<u16> = None;
    let mut head_fallback: Option<HostProbe> = None;
    if let Ok(resp) = head_result {
        if resp.status().is_success() {
            let probe = probe_from_response(plugin, resp, false);
            // Une taille connue suffit : pas besoin d'une seconde requête.
            if probe.content_length.is_some() {
                return Ok(probe);
            }
            head_fallback = Some(probe);
        } else {
            last_status = Some(resp.status().as_u16());
        }
    }

    // Repli : certaines CDN refusent HEAD, ou répondent sans Content-Length.
    // Un GET `Range: bytes=0-0` donne alors la taille via Content-Range.
    let get_result = plugin
        .prepare_request(client, url, Method::GET, Some(RangeSpec::Inclusive(0, 0)))
        .send()
        .await;
    match get_result {
        Ok(resp) => {
            let status = resp.status();
            if status.is_success() {
                let probe = probe_from_response(plugin, resp, true);
                if probe.content_length.is_some() || status.as_u16() == 206 {
                    return Ok(probe);
                }
                return Ok(head_fallback.unwrap_or(probe));
            }
            if status.as_u16() == 416 {
                // Fichier vide : la plage 0-0 est refusée.
                let mut probe = probe_from_response(plugin, resp, false);
                probe.status = 200;
                probe.content_length = Some(0);
                return Ok(probe);
            }
            if let Some(fallback) = head_fallback {
                return Ok(fallback);
            }
            let code = status.as_u16();
            return Err(HostError::Http {
                status: code,
                message: plugin.explain_error(Some(code), "requête refusée par l'hôte"),
            });
        }
        Err(err) => {
            if let Some(fallback) = head_fallback {
                return Ok(fallback);
            }
            let detail = err.to_string();
            if let Some(code) = last_status {
                return Err(HostError::Http {
                    status: code,
                    message: plugin.explain_error(Some(code), &detail),
                });
            }
            return Err(HostError::Network(plugin.explain_error(None, &detail)));
        }
    }
}

/// Vérification générique : fichier présent, non vide, taille attendue.
pub fn default_verify(path: &Path, expected_size: Option<u64>) -> Result<Verification, HostError> {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(err) => {
            return Ok(Verification {
                ok: false,
                size: 0,
                message: format!("Fichier introuvable : {err}"),
                warning: None,
            })
        }
    };
    let size = meta.len();
    if !meta.is_file() {
        return Ok(Verification {
            ok: false,
            size,
            message: "Le téléchargement n'est pas un fichier.".to_string(),
            warning: None,
        });
    }
    if size == 0 {
        return Ok(Verification {
            ok: false,
            size,
            message: "Le fichier téléchargé est vide.".to_string(),
            warning: None,
        });
    }
    if let Some(expected) = expected_size {
        if expected > 0 && expected != size {
            return Ok(Verification {
                ok: false,
                size,
                message: format!(
                    "Taille incorrecte : {} octets reçus au lieu de {}.",
                    size, expected
                ),
                warning: None,
            });
        }
    }
    Ok(Verification {
        ok: true,
        size,
        message: "Fichier vérifié.".to_string(),
        warning: None,
    })
}

pub fn default_explain_error(status: Option<u16>, detail: &str) -> String {
    match status {
        Some(400) => "Requête refusée par le serveur (400).".to_string(),
        Some(401) => "Le serveur demande une authentification (401).".to_string(),
        Some(403) => "Accès refusé par le serveur (403). Le lien est peut-être expiré.".to_string(),
        Some(404) => "Fichier introuvable sur le serveur (404).".to_string(),
        Some(408) => "Le serveur a mis trop de temps à répondre (408).".to_string(),
        Some(416) => "Plage de reprise refusée par le serveur (416).".to_string(),
        Some(429) => "Trop de requêtes : le serveur limite l'accès (429). Réessaie plus tard.".to_string(),
        Some(code) if code >= 500 => format!("Le serveur est indisponible ou en erreur ({code}). Réessaie plus tard."),
        Some(code) => format!("Le serveur a renvoyé l'erreur HTTP {code}."),
        None => {
            if detail.trim().is_empty() {
                "Connexion impossible. Vérifie le réseau puis réessaie.".to_string()
            } else {
                format!("Connexion impossible : {detail}")
            }
        }
    }
}

/// Lit les premiers octets d'un fichier (pour la vérification du contenu).
pub fn read_head(path: &Path, max: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut buf = vec![0u8; max];
    let n = file.read(&mut buf)?;
    buf.truncate(n);
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hosts::registry::HostRegistry;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn plages_http() {
        assert_eq!(RangeSpec::From(10).header_value(), "bytes=10-");
        assert_eq!(RangeSpec::Inclusive(10, 20).header_value(), "bytes=10-20");
    }

    #[test]
    fn resolution_des_hotes_connus() {
        let reg = HostRegistry::with_defaults();
        assert_eq!(
            reg.resolve(&url("https://archive.org/download/x/y.pkg")).id(),
            "archive_org"
        );
        assert_eq!(
            reg.resolve(&url("http://zeus.dl.playstation.net/cdn/x.pkg")).id(),
            "zeus_playstation"
        );
        assert_eq!(
            reg.resolve(&url("http://gs.ww.np.dl.playstation.net/ppkg/np/x.pkg")).id(),
            "gs_playstation"
        );
        assert_eq!(
            reg.resolve(&url("https://raw.githubusercontent.com/a/b/main/c.jpg")).id(),
            "github_raw"
        );
    }

    #[test]
    fn hote_inconnu_passe_par_le_generique() {
        let reg = HostRegistry::with_defaults();
        let plugin = reg.resolve(&url("https://exemple-inconnu.tld/fichier.bin"));
        assert_eq!(plugin.id(), "generic_http");
        let msgs = plugin.explain_error(Some(404), "");
        assert!(msgs.contains("404"));
        assert!(plugin
            .headers(&url("https://exemple-inconnu.tld/x"))
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("User-Agent") && v.contains("CygnusLoader")));
    }

    #[test]
    fn erreurs_des_plugins() {
        let reg = HostRegistry::with_defaults();
        let ps = reg.resolve(&url("http://zeus.dl.playstation.net/x.pkg"));
        assert!(ps.explain_error(Some(403), "").contains("PlayStation"));
        let ia = reg.resolve(&url("https://archive.org/download/a/b"));
        assert!(ia.explain_error(Some(404), "").contains("Internet Archive"));
        let gh = reg.resolve(&url("https://raw.githubusercontent.com/a/b/c"));
        assert!(gh.explain_error(Some(429), "").contains("GitHub"));
    }

    #[test]
    fn verification_generique() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f.bin");
        assert!(!default_verify(&path, None).unwrap().ok);
        assert!(default_verify(&path, None).is_ok());
        std::fs::write(&path, b"abc").unwrap();
        assert!(default_verify(&path, Some(3)).unwrap().ok);
        assert!(!default_verify(&path, Some(4)).unwrap().ok);
    }
}
