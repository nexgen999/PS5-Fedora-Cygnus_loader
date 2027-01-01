# Écrire un plugin d'hôte

Chaque hôte de téléchargement est un **plugin séparé**. Le gestionnaire de
téléchargements ne connaît que l'interface `HostPlugin` et le registre : ajouter
ou modifier un plugin ne touche jamais au cœur.

Code : `crates/cygnus-core/src/hosts/`.

## Hôtes fournis

| Plugin | Identifiant | Détection | Fichier |
| --- | --- | --- | --- |
| Internet Archive | `archive_org` | `archive.org` et `*.archive.org` | `archive_org.rs` |
| PlayStation Zeus | `zeus_playstation` | `zeus.dl.playstation.net` | `zeus_playstation.rs` |
| PlayStation GS | `gs_playstation` | `gs.ww.np.dl.playstation.net` | `gs_playstation.rs` |
| GitHub brut | `github_raw` | `raw.githubusercontent.com` | `github_raw.rs` |
| HTTP générique | `generic_http` | toute URL http/https (repli) | `generic.rs` |

Le registre (`registry.rs`) essaie les plugins dans l'ordre, puis tombe sur le
plugin générique. Aucun hôte n'est bloqué.

## Interface `HostPlugin`

```rust
#[async_trait]
pub trait HostPlugin: Send + Sync {
    /// Identifiant stable (ex. `archive_org`).
    fn id(&self) -> &'static str;
    /// Nom lisible affiché dans l'interface.
    fn display_name(&self) -> &'static str;
    /// Description courte (réglages, documentation).
    fn description(&self) -> &'static str { "" }

    /// Vrai si l'URL appartient à cet hôte (domaine ou motif d'URL).
    fn matches(&self, url: &Url) -> bool;

    /// En-têtes propres à l'hôte (par défaut : en-têtes communs).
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
    ) -> RequestBuilder { /* comportement par défaut */ }

    /// Interroge l'hôte : taille, plages, nom de fichier.
    async fn probe(&self, client: &Client, url: &Url) -> Result<HostProbe, HostError> { /* défaut */ }

    /// Le plugin autorise-t-il le téléchargement segmenté ?
    fn supports_segmented(&self, _url: &Url, probe: &HostProbe) -> bool {
        probe.accept_ranges && probe.content_length.unwrap_or(0) > 0
    }

    /// Vérifie le fichier téléchargé (taille, contenu propre à l'hôte).
    async fn verify(
        &self,
        path: &Path,
        expected_size: Option<u64>,
    ) -> Result<Verification, HostError> { /* défaut : taille */ }

    /// Transforme une erreur HTTP en message clair.
    fn explain_error(&self, status: Option<u16>, detail: &str) -> String { /* défaut */ }
}
```

Les valeurs par défaut conviennent à un hôte HTTP simple. On surcharge donc
souvent seulement `id`, `display_name`, `description`, `matches`, `headers`,
`verify` et `explain_error`.

## Exemple complet

Fichier `crates/cygnus-core/src/hosts/example_host.rs` :

```rust
//! Plugin d'exemple : fichiers sur `files.example.org`.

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
        "Fichiers hébergés sur files.example.org."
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
        // Certains hôtes exigent un Referer ou un jeton.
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
            check.message = "Fichier vide.".to_string();
        }
        Ok(check)
    }

    fn explain_error(&self, status: Option<u16>, detail: &str) -> String {
        match status {
            Some(403) => "Example Files refuse l'accès (403).".to_string(),
            Some(404) => "Fichier introuvable sur Example Files (404).".to_string(),
            _ => default_explain_error(status, detail),
        }
    }
}
```

## Enregistrer le plugin

1. Déclarer le module dans `crates/cygnus-core/src/hosts/mod.rs` :

   ```rust
   pub mod example_host;
   ```

2. Ajouter le plugin dans `crates/cygnus-core/src/hosts/registry.rs`, dans
   `builtin_plugins()`, **avant** le plugin générique (il est ajouté
   automatiquement en dernier) :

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

   C'est tout : `downloads.rs`, Tauri et l'interface n'ont pas besoin de
   changer. La liste des plugins dans **Réglages → Plugins** et la détection
   de l'hôte dans le formulaire des téléchargements se mettent à jour
   automatiquement.

Pour un plugin seulement disponible dans un test ou une variante, utiliser :

```rust
let registry = HostRegistry::with_defaults().with_extra(Arc::new(ExampleHostPlugin));
```

## Bonnes pratiques

- **Détection par domaine** : accepter le domaine exact et ses sous-domaines
  (`host == "x"` ou `host.ends_with(".x")`), en minuscules.
- **Ne jamais bloquer** : un plugin ne doit pas refuser une URL qui ne lui
  appartient pas ; c'est le rôle de `matches`. Le générique couvre le reste.
- **En-têtes** : partir de `base_headers(url)` (User-Agent Cygnus Loader,
  `Accept-Encoding: identity` pour garder la taille réelle) et ajouter ce que
  l'hôte exige (`Referer`, jeton, etc.).
- **Plages** : `prepare_request` ajoute `Range` quand `range` est fourni. La
  reprise et le segmenté s'appuient sur `probe` (`accept_ranges`,
  `content_length`) et sur `supports_segmented`.
- **Vérification** : `verify` reçoit le fichier écrit et la taille attendue.
  Vérifier au minimum la taille, puis le contenu propre à l'hôte (par exemple
  un en-tête ou une page HTML d'erreur, comme le fait `archive_org.rs`).
- **Erreurs** : `explain_error` rend un message clair en français pour
  l'utilisateur. Les erreurs réseau (statut 408, 425, 429, 5xx) sont
  considérées comme temporaires par `HostError::is_transient`.
- **Tests** : ajouter un test dans le module ou dans
  `crates/cygnus-core/tests/` : au moins `matches` pour les bonnes et mauvaises
  URL, puis `verify` sur un fichier temporaire.

## Tester

```bash
cargo test -p cygnus-core
```

Les tests existants couvrent la détection des hôtes, les en-têtes, la
vérification de taille, les téléchargements HTTP avec et sans plages, et la
reprise.
