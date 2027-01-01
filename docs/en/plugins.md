# Write a host plugin

Every download host is a **separate plugin**. The download manager only knows
the `HostPlugin` trait and the registry: adding or changing a plugin never
touches the core.

Code: `crates/cygnus-core/src/hosts/`.

## Built-in hosts

| Plugin | Id | Match | File |
| --- | --- | --- | --- |
| Internet Archive | `archive_org` | `archive.org` and `*.archive.org` | `archive_org.rs` |
| PlayStation Zeus | `zeus_playstation` | `zeus.dl.playstation.net` | `zeus_playstation.rs` |
| PlayStation GS | `gs_playstation` | `gs.ww.np.dl.playstation.net` | `gs_playstation.rs` |
| GitHub raw | `github_raw` | `raw.githubusercontent.com` | `github_raw.rs` |
| Generic HTTP | `generic_http` | any http/https URL (fallback) | `generic.rs` |

The registry tries plugins in order and falls back to the generic plugin. No
host is blocked.

## The `HostPlugin` trait

```rust
#[async_trait]
pub trait HostPlugin: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn description(&self) -> &'static str { "" }

    /// True when the URL belongs to this host (domain or URL pattern).
    fn matches(&self, url: &Url) -> bool;

    /// Host-specific headers (default: base headers).
    fn headers(&self, url: &Url) -> Vec<(String, String)> {
        base_headers(url)
    }

    /// Prepare a request (method, headers, optional range).
    fn prepare_request(
        &self,
        client: &Client,
        url: &Url,
        method: Method,
        range: Option<RangeSpec>,
    ) -> RequestBuilder { /* default behaviour */ }

    /// Ask the host: size, ranges, filename.
    async fn probe(&self, client: &Client, url: &Url) -> Result<HostProbe, HostError> { /* default */ }

    /// Does the plugin allow segmented download for this URL?
    fn supports_segmented(&self, _url: &Url, probe: &HostProbe) -> bool {
        probe.accept_ranges && probe.content_length.unwrap_or(0) > 0
    }

    /// Verify the downloaded file (size, host-specific content).
    async fn verify(
        &self,
        path: &Path,
        expected_size: Option<u64>,
    ) -> Result<Verification, HostError> { /* default: size */ }

    /// Turn an HTTP error into a clear message for the user.
    fn explain_error(&self, status: Option<u16>, detail: &str) -> String { /* default */ }
}
```

Defaults fit a simple HTTP host. Most plugins only override `id`,
`display_name`, `description`, `matches`, `headers`, `verify` and
`explain_error`.

## Complete example

File `crates/cygnus-core/src/hosts/example_host.rs`:

```rust
use super::{
    base_headers, default_explain_error, default_verify, HostError, HostPlugin, Verification,
};
use async_trait::async_trait;
use reqwest::Client;
use std::path::Path;
use url::Url;

pub struct ExampleHostPlugin;

#[async_trait]
impl HostPlugin for ExampleHostPlugin {
    fn id(&self) -> &'static str {
        "example_host"
    }

    fn display_name(&self) -> &'static str {
        "Example Files"
    }

    fn description(&self) -> &'static str {
        "Files hosted on files.example.org."
    }

    fn matches(&self, url: &Url) -> bool {
        let Some(host) = url.host_str() else {
            return false;
        };
        let host = host.to_lowercase();
        host == "files.example.org" || host.ends_with(".files.example.org")
    }

    fn headers(&self, url: &Url) -> Vec<(String, String)> {
        let mut headers = base_headers(url);
        headers.push(("Referer".to_string(), "https://example.org/".to_string()));
        headers
    }

    async fn verify(
        &self,
        path: &Path,
        expected_size: Option<u64>,
    ) -> Result<Verification, HostError> {
        let mut check = default_verify(path, expected_size)?;
        if check.ok && check.size == 0 {
            check.ok = false;
            check.message = "Empty file.".to_string();
        }
        Ok(check)
    }

    fn explain_error(&self, status: Option<u16>, detail: &str) -> String {
        match status {
            Some(403) => "Example Files refused access (403).".to_string(),
            Some(404) => "File not found on Example Files (404).".to_string(),
            _ => default_explain_error(status, detail),
        }
    }
}
```

## Register the plugin

1. Declare the module in `crates/cygnus-core/src/hosts/mod.rs`:

   ```rust
   pub mod example_host;
   ```

2. Add the plugin to `builtin_plugins()` in
   `crates/cygnus-core/src/hosts/registry.rs`, **before** the generic plugin
   (which is appended automatically):

   ```rust
   use super::example_host::ExampleHostPlugin;

   pub fn builtin_plugins() -> Vec<Arc<dyn HostPlugin>> {
       vec![
           Arc::new(ArchiveOrgPlugin),
           Arc::new(ZeusPlaystationPlugin),
           Arc::new(GsPlaystationPlugin),
           Arc::new(GithubRawPlugin),
           Arc::new(ExampleHostPlugin),
       ]
   }
   ```

That is all: `downloads.rs`, Tauri and the UI need no change. The plugin list
in **Settings → Plugins** and host detection in the download form update
automatically.

For a plugin used only in a test or variant:

```rust
let registry = HostRegistry::with_defaults().with_extra(Arc::new(ExampleHostPlugin));
```

## Best practices

- **Domain match**: accept the exact domain and its subdomains, lowercased.
- **Never block**: a plugin must not reject URLs that are not its own; that is
  `matches`' job. The generic plugin covers everything else.
- **Headers**: start from `base_headers(url)` (Cygnus Loader User-Agent,
  `Accept-Encoding: identity` to keep the real size) and add what the host
  requires (`Referer`, tokens…).
- **Ranges**: `prepare_request` adds `Range` when provided. Resume and
  segmentation rely on `probe` (`accept_ranges`, `content_length`) and
  `supports_segmented`.
- **Verification**: `verify` receives the written file and expected size.
  Check at least the size, then host-specific content (for example an HTML
  error page, as `archive_org.rs` does).
- **Errors**: `explain_error` returns a clear message for the user. Network
  errors (status 408, 425, 429, 5xx) are transient (`HostError::is_transient`).
- **Tests**: add a test for `matches` (good and bad URLs) and `verify` on a
  temporary file.

## Test

```bash
cargo test -p cygnus-core
```

Existing tests cover host detection, headers, size verification, HTTP
downloads with and without ranges, and resume.
