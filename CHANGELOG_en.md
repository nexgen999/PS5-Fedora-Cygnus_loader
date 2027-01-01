# Changelog

## 0.0.1 — January 1, 2027

First release of **Cygnus Loader**, a PS5 game catalog browser and launcher for
Fedora (Tauri 2, Rust, WebKitGTK 4.1).

### Catalog

- Reads the evoX CoreOS Pegasus Store export (`index.json`, `catalogs/*.json`,
  `catalog_full.json`).
- Light load by default, full catalog on demand.
- Incremental update by comparing `generatedAt`.
- Missing or unknown fields, unknown sources and new files are tolerated.
- Instant search, filters by category / source / NPS type / genre, sorting,
  favorites filter.

### Interface

- Dashboard: counters per platform and per source, live speed curve, active
  and finished downloads, downloaded size, disk space, cache, catalog state and
  date.
- Cover grid, game page with banner, screenshots, description, ratings,
  genres, publishers, date, size.
- Grouping by `titleId`: game, DLC, updates, `hasUpdates` badge, download all
  or a selection.
- Favorites, history, settings, 13 languages, right-to-left Arabic.
- Keyboard, gamepad and mouse navigation, fullscreen.
- On-disk image cache with fallback image.

### Downloads

- Queue, pause, resume, cancel, retry, 1 to 6 concurrent downloads.
- Resume after interruption, segmented download when the host allows it.
- Speed, remaining time, configurable folder, clean file names.
- Pasted URL, open in browser or in the file manager.

### Hosts and installation

- Hosts as plugins: Internet Archive, PlayStation (zeus and gs.ww), GitHub raw,
  generic HTTP plugin. See `docs/en/plugins.md`.
- One-line install (`install.sh`) with automatic system components.
- Release archive, RPM package and Fedora CI on tag (`vX.Y.Z`).
- Rust tests for the export parser, filters, plugins, HTTP downloads and local
  store.

### Known limitations

- Tauri build and run on the PS5 still need to be checked on Fedora.
- No AppImage package yet.
