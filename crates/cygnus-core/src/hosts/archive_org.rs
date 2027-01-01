//! Plugin Internet Archive (`archive.org` et sous-domaines).

use super::{
    base_headers, default_verify, read_head, HostError, HostPlugin, Verification,
};
use async_trait::async_trait;
use reqwest::Client;
use std::path::Path;
use url::Url;

pub struct ArchiveOrgPlugin;

#[async_trait]
impl HostPlugin for ArchiveOrgPlugin {
    fn id(&self) -> &'static str {
        "archive_org"
    }

    fn display_name(&self) -> &'static str {
        "Internet Archive"
    }

    fn description(&self) -> &'static str {
        "Fichiers et miroirs hébergés sur archive.org (redirections et plages HTTP)."
    }

    fn matches(&self, url: &Url) -> bool {
        let Some(host) = url.host_str() else {
            return false;
        };
        let host = host.to_lowercase();
        host == "archive.org" || host.ends_with(".archive.org")
    }

    fn headers(&self, url: &Url) -> Vec<(String, String)> {
        let mut headers = base_headers(url);
        headers.push(("Referer".to_string(), "https://archive.org/".to_string()));
        headers
    }

    async fn probe(&self, client: &Client, url: &Url) -> Result<super::HostProbe, HostError> {
        super::default_probe(self, client, url).await
    }

    async fn verify(
        &self,
        path: &Path,
        expected_size: Option<u64>,
    ) -> Result<Verification, HostError> {
        let mut check = default_verify(path, expected_size)?;
        if check.ok {
            // Un fichier introuvable sur archive.org peut arriver sous forme de page HTML.
            if let Ok(head) = read_head(path, 512) {
                let text = String::from_utf8_lossy(&head).trim_start().to_lowercase();
                if text.starts_with("<!doctype html") || text.starts_with("<html") {
                    check.ok = false;
                    check.message =
                        "Le fichier reçu est une page HTML, pas le fichier attendu.".to_string();
                }
            }
        }
        Ok(check)
    }

    fn explain_error(&self, status: Option<u16>, detail: &str) -> String {
        match status {
            Some(401) | Some(403) => {
                "Internet Archive refuse l'accès à ce fichier (403). Réessaie plus tard ou choisis un autre miroir.".to_string()
            }
            Some(404) => {
                "Fichier introuvable sur Internet Archive (404). L'élément a peut-être été retiré.".to_string()
            }
            Some(429) => {
                "Internet Archive limite les requêtes (429). Patiente un peu avant de réessayer.".to_string()
            }
            Some(code) if code >= 500 => {
                format!("Internet Archive est temporairement indisponible ({code}). Réessaie plus tard.")
            }
            _ => super::default_explain_error(status, detail),
        }
    }
}
