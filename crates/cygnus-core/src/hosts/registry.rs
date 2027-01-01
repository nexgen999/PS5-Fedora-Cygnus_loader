//! Registre des plugins d'hôtes.
//!
//! Pour ajouter un hôte : créer un fichier dans `hosts/`, implémenter
//! `HostPlugin`, puis ajouter une ligne dans `builtin_plugins()` ci-dessous.
//! Le gestionnaire de téléchargements n'a pas besoin d'être modifié.

use super::archive_org::ArchiveOrgPlugin;
use super::generic::GenericHttpPlugin;
use super::github_raw::GithubRawPlugin;
use super::gs_playstation::GsPlaystationPlugin;
use super::zeus_playstation::ZeusPlaystationPlugin;
use super::{HostError, HostPlugin, PluginInfo};
use std::sync::Arc;
use url::Url;

/// Ordre de priorité : les plugins spécifiques d'abord, le générique en dernier.
pub fn builtin_plugins() -> Vec<Arc<dyn HostPlugin>> {
    vec![
        Arc::new(ArchiveOrgPlugin),
        Arc::new(ZeusPlaystationPlugin),
        Arc::new(GsPlaystationPlugin),
        Arc::new(GithubRawPlugin),
    ]
}

#[derive(Clone)]
pub struct HostRegistry {
    plugins: Arc<Vec<Arc<dyn HostPlugin>>>,
    generic: Arc<dyn HostPlugin>,
}

impl Default for HostRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl HostRegistry {
    /// Registre standard : plugins intégrés + plugin générique de repli.
    pub fn with_defaults() -> Self {
        Self::with_plugins(builtin_plugins())
    }

    /// Construit un registre avec des plugins supplémentaires ou personnalisés.
    /// Le plugin générique HTTP reste toujours disponible en dernier recours.
    pub fn with_plugins(plugins: Vec<Arc<dyn HostPlugin>>) -> Self {
        let mut all = plugins;
        let generic: Arc<dyn HostPlugin> = Arc::new(GenericHttpPlugin);
        if !all.iter().any(|p| p.id() == generic.id()) {
            all.push(generic.clone());
        }
        Self {
            plugins: Arc::new(all),
            generic,
        }
    }

    /// Ajoute un plugin à la fin (avant le générique).
    pub fn with_extra(mut self, plugin: Arc<dyn HostPlugin>) -> Self {
        let mut list = (*self.plugins).clone();
        let insert_at = list
            .iter()
            .position(|p| p.id() == self.generic.id())
            .unwrap_or(list.len());
        list.insert(insert_at, plugin);
        self.plugins = Arc::new(list);
        self
    }

    /// Premier plugin qui reconnaît l'URL, sinon le plugin générique.
    pub fn resolve(&self, url: &Url) -> Arc<dyn HostPlugin> {
        for plugin in self.plugins.iter() {
            if plugin.matches(url) {
                return plugin.clone();
            }
        }
        self.generic.clone()
    }

    /// Analyse une URL texte puis choisit le plugin.
    pub fn resolve_str(&self, raw: &str) -> Result<(Url, Arc<dyn HostPlugin>), HostError> {
        let url = Url::parse(raw.trim()).map_err(|e| HostError::InvalidUrl(e.to_string()))?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(HostError::InvalidUrl(
                "seules les adresses http:// et https:// sont acceptées".to_string(),
            ));
        }
        if url.host_str().is_none() {
            return Err(HostError::InvalidUrl("domaine manquant".to_string()));
        }
        let plugin = self.resolve(&url);
        Ok((url, plugin))
    }

    pub fn list(&self) -> Vec<PluginInfo> {
        self.plugins
            .iter()
            .map(|p| PluginInfo {
                id: p.id().to_string(),
                display_name: p.display_name().to_string(),
                description: p.description().to_string(),
                generic: p.id() == self.generic.id(),
            })
            .collect()
    }
}
