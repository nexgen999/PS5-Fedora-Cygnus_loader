# Cygnus Loader guide

Cygnus Loader reads the **evoX CoreOS Pegasus Store** catalog and downloads
files from the catalog links. This guide covers installation, screens and
settings.

## 1. Installation

Fedora 41 or newer.

```bash
curl -fsSL https://raw.githubusercontent.com/nexgen999/PS5-Fedora-Cygnus_loader/main/install.sh | bash
```

Options: `--source DIR` (local archive or repository), `--no-deps` (no system
packages), `--skip-build` (require a compiled binary), `--uninstall`.

The app is copied to `~/.local/opt/cygnus-loader`, with a
`~/.local/bin/cygnus-loader` symlink, a menu entry and icons. Missing system
components (WebKitGTK 4.1, GTK 3, `librsvg2`, `xdg-utils`, plus development
packages, Rust and Node/npm when compiling) are installed automatically with
`pkexec` + `dnf`.

At first launch, if no catalog is stored yet, the app downloads the **light
catalog** from the export.

### Uninstall

```bash
~/.local/opt/cygnus-loader/install.sh --uninstall
```

Settings, cache and downloads are kept.

## 2. Screens

- **Dashboard**: featured covers and banners, entry counters, live download
  speed with a curve, active and finished downloads, downloaded size, free
  disk space, image cache size, platform and source breakdown, catalog state
  (`generatedAt`, mode, entry count, update state).
- **Catalog**: instant search, filters by category, source, NoPayStation type
  and genre, sorting, favorites only. A button loads the **full catalog** or
  returns to the light mode. An update button compares `generatedAt` and only
  downloads changed files. Missing or default covers use a local fallback.
- **Game page**: banner, cover, badges, plain-text description, ratings,
  genres, publishers, release date, size, screenshots gallery, links with
  download / copy / open in browser. The **titleId group** lists the game, its
  DLC and updates together with GAME / UPDATE / DLC labels and an update badge
  (`hasUpdates`). Download all at once or select items. Favorite button
  (star, F key or Y button).
- **Favorites**: dedicated view with search and quick removal.
- **Downloads**: pasted URL and optional name; each row shows progress, size,
  speed, remaining time and state; pause, resume, cancel, retry, remove, clear
  completed. Interrupted downloads resume on the next start using `Range`
  when supported. Segmented download is used when enabled and the host reports
  `Accept-Ranges` with a known size. Concurrent limit: 1 to 6.
- **History**: game or name, link, date, size, folder, state, host, error.
  Search, remove one row, clear all with confirmation.
- **Settings**: destination folder, concurrency, segmented mode, export base
  URL, auto catalog update, cache size and clear, language, fullscreen, plugin
  list, about.

## 3. Keyboard and gamepad

| Action | Keyboard | Gamepad |
| --- | --- | --- |
| Move | Arrows | D-pad or left stick |
| Confirm | Enter or Space | A |
| Back / close | Escape or Backspace | B |
| Favorite | F | Y |
| Search | `/` | Select |
| Previous / next view | sidebar | LB / RB |
| Fullscreen | F11 | X or Start |

## 4. Files

| Content | Location |
| --- | --- |
| Settings, favorites, history | `~/.config/cygnus-loader/store.json` |
| Catalog | `~/.local/share/cygnus-loader/catalog/` |
| Image cache | `~/.local/share/cygnus-loader/images/` |
| Queue and resume state | `~/.local/share/cygnus-loader/downloads/` |
| Downloads | `~/Downloads/Cygnus-Loader` (default) |

## 5. Store export

Entry point: `https://nexgen999.github.io/evoX-CoreOS_Pegasus-Store/export/`.
`index.json` gives `schemaVersion`, `generatedAt`, `totals`, `categories`,
`counts` and `files[]`. Light mode reads `catalogs/base-*.json` and
`catalogs/nps-*.json`; full mode reads `catalog_full.json` (or `.gz`). Unknown
fields, sources and files never stop the app. A custom export URL can be set in
**Settings → Catalog** (it must end with `/`).

## 6. Troubleshooting

- **Window does not open**: install `webkit2gtk4.1 gtk3 librsvg2 xdg-utils`.
- **Build fails**: install the `-devel` packages listed in the README.
- **Empty catalog**: check the network, then run an update in Settings → Catalog.
- **Missing image**: a fallback image is shown; clear the cache in Settings.
- **Download error**: the row shows the host message; use Retry or try another
  mirror on the game page.
