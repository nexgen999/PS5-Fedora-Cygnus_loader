//! Plugin GitHub raw (`raw.githubusercontent.com`).

use super::{base_headers, default_verify, HostError, HostPlugin, Verification};
use async_trait::async_trait;
use std::path::Path;
use url::Url;

pub struct GithubRawPlugin;

#[async_trait]
impl HostPlugin for GithubRawPlugin {
    fn id(&self) -> &'static str {
        "github_raw"
    }

    fn display_name(&self) -> &'static str {
        "GitHub (raw)"
    }

    fn description(&self) -> &'static str {
        "Fichiers bruts des dépôts GitHub : jaquettes, catalogues et petits fichiers."
    }

    fn matches(&self, url: &Url) -> bool {
        url.host_str()
            .map(|h| h.eq_ignore_ascii_case("raw.githubusercontent.com"))
            .unwrap_or(false)
    }

    fn headers(&self, url: &Url) -> Vec<(String, String)> {
        let mut headers = base_headers(url);
        headers.push(("Accept".to_string(), "*/*".to_string()));
        headers
    }

    async fn verify(
        &self,
        path: &Path,
        expected_size: Option<u64>,
    ) -> Result<Verification, HostError> {
        default_verify(path, expected_size)
    }

    fn explain_error(&self, status: Option<u16>, detail: &str) -> String {
        match status {
            Some(404) => {
                "Fichier introuvable sur GitHub (404). Le dépôt ou la branche a peut-être changé.".to_string()
            }
            Some(429) => {
                "GitHub limite les requêtes (429). Réessaie dans quelques minutes.".to_string()
            }
            Some(403) => {
                "GitHub refuse l'accès (403). Vérifie le lien ou réessaie plus tard.".to_string()
            }
            _ => super::default_explain_error(status, detail),
        }
    }
}
