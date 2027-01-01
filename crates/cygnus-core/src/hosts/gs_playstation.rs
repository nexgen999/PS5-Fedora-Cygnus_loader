//! Plugin du CDN PlayStation `gs.ww.np.dl.playstation.net`.

use super::playstation_common::{
    explain_playstation_error, is_playstation_host, playstation_headers,
    verify_playstation_pkg,
};
use super::{HostError, HostPlugin, Verification};
use async_trait::async_trait;
use std::path::Path;
use url::Url;

pub struct GsPlaystationPlugin;

#[async_trait]
impl HostPlugin for GsPlaystationPlugin {
    fn id(&self) -> &'static str {
        "gs_playstation"
    }

    fn display_name(&self) -> &'static str {
        "PlayStation CDN · GS"
    }

    fn description(&self) -> &'static str {
        "PKG servis par gs.ww.np.dl.playstation.net (mises à jour PS Vita et PSP)."
    }

    fn matches(&self, url: &Url) -> bool {
        is_playstation_host(url, "gs.ww.np.dl.playstation.net")
    }

    fn headers(&self, url: &Url) -> Vec<(String, String)> {
        playstation_headers(url)
    }

    async fn verify(
        &self,
        path: &Path,
        expected_size: Option<u64>,
    ) -> Result<Verification, HostError> {
        verify_playstation_pkg(path, expected_size)
    }

    fn explain_error(&self, status: Option<u16>, detail: &str) -> String {
        explain_playstation_error(status, detail)
    }
}
