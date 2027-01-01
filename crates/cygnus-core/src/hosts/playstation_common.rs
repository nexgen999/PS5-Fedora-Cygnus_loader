//! Code partagé par les plugins du CDN PlayStation (zeus, gs).

use super::{base_headers, default_verify, read_head, HostError, HostPlugin, Verification};
use std::path::Path;
use url::Url;

pub fn playstation_headers(url: &Url) -> Vec<(String, String)> {
    let mut headers = base_headers(url);
    // Le CDN PlayStation attend un client simple et ne veut pas de compression.
    headers.retain(|(k, _)| !k.eq_ignore_ascii_case("Referer"));
    headers.push(("Accept".to_string(), "*/*".to_string()));
    headers
}

/// Vérifie un PKG PlayStation : taille, présence et en-tête magique `\x7fPKG`.
pub fn verify_playstation_pkg(
    path: &Path,
    expected_size: Option<u64>,
) -> Result<Verification, HostError> {
    let mut check = default_verify(path, expected_size)?;
    if !check.ok {
        return Ok(check);
    }
    let is_pkg = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pkg"))
        .unwrap_or(false);
    if is_pkg {
        let head = read_head(path, 4).map_err(|e| HostError::Verify(e.to_string()))?;
        if head.len() < 4 || &head[..4] != b"\x7fPKG" {
            check.ok = false;
            check.message =
                "Le fichier n'a pas l'en-tête PKG attendu. Le lien n'est peut-être pas un PKG valide.".to_string();
            return Ok(check);
        }
        check.message = "PKG PlayStation vérifié (taille et en-tête).".to_string();
    }
    Ok(check)
}

pub fn explain_playstation_error(status: Option<u16>, detail: &str) -> String {
    match status {
        Some(400) => "Le CDN PlayStation a refusé la requête (400).".to_string(),
        Some(401) | Some(403) => {
            "Le CDN PlayStation refuse l'accès (403). Le lien est peut-être expiré ou réservé à une région.".to_string()
        }
        Some(404) => {
            "Fichier PKG introuvable sur le CDN PlayStation (404). Le lien du catalogue n'est plus valide.".to_string()
        }
        Some(408) | Some(504) => {
            "Le CDN PlayStation met trop de temps à répondre. Réessaie dans un instant.".to_string()
        }
        Some(416) => {
            "Le CDN PlayStation a refusé la reprise (416). Relance le téléchargement depuis zéro.".to_string()
        }
        Some(429) => {
            "Le CDN PlayStation limite les requêtes (429). Patiente avant de réessayer.".to_string()
        }
        Some(code) if code >= 500 => {
            format!("Le CDN PlayStation est temporairement indisponible ({code}). Réessaie plus tard.")
        }
        _ => super::default_explain_error(status, detail),
    }
}

pub fn is_pkg_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pkg"))
        .unwrap_or(false)
}

/// Petit utilitaire commun pour les tests des plugins PlayStation.
#[allow(dead_code)]
pub fn is_playstation_host(url: &Url, host: &str) -> bool {
    url.host_str()
        .map(|h| h.eq_ignore_ascii_case(host))
        .unwrap_or(false)
        && matches!(url.scheme(), "http" | "https")
}

#[allow(dead_code)]
pub fn _assert_trait_object<T: HostPlugin>() {}
