//! Plugin générique HTTP/HTTPS : couvre tous les hôtes simples et inconnus.

use super::{base_headers, HostPlugin};
use url::Url;

pub struct GenericHttpPlugin;

impl HostPlugin for GenericHttpPlugin {
    fn id(&self) -> &'static str {
        "generic_http"
    }

    fn display_name(&self) -> &'static str {
        "HTTP générique"
    }

    fn description(&self) -> &'static str {
        "Téléchargement HTTP/HTTPS classique avec reprise par Range."
    }

    fn matches(&self, url: &Url) -> bool {
        matches!(url.scheme(), "http" | "https")
    }

    fn headers(&self, url: &Url) -> Vec<(String, String)> {
        base_headers(url)
    }
}
