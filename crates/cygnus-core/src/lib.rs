//! Cœur de Cygnus Loader.
//!
//! Ce crate ne dépend ni de Tauri ni de GTK : il peut être testé seul avec
//! `cargo test -p cygnus-core`. L'application Tauri ne fait qu'exposer ces
//! fonctions à l'interface web.

pub mod cache;
pub mod catalog;
pub mod downloads;
pub mod hosts;
pub mod models;
pub mod store;

pub use cache::{CacheStats, CachedImageData, ImageCache};
pub use catalog::{
    CatalogLoadResult, CatalogQuery, CatalogService, CatalogStatus, EntrySummary, FacetItem,
    Facets, FileChange, QueryResult, UpdateInfo,
};
pub use downloads::{
    DownloadEvent, DownloadItem, DownloadManager, DownloadStatus, EnqueueRequest, HistoryEntry,
    ManagerConfig,
};
pub use models::{
    entry_kind, is_default_cover_url, parse_entries, parse_entry, DownloadLink, EntryKind,
    GameEntry, CatalogFile, CatalogIndex,
};
pub use store::{default_download_dir, AppStore, PersistedStore, Settings};
