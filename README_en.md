<p align="center">
  <img src="app/icons/cygnus-loader.png" width="120" alt="Cygnus Loader">
</p>

<h1 align="center">Cygnus Loader</h1>

<p align="center">
  <img alt="version" src="https://img.shields.io/badge/version-0.0.1-blue">
  <img alt="licence" src="https://img.shields.io/badge/licence-GPL--3.0--or--later-green">
  <img alt="Fedora" src="https://img.shields.io/badge/Fedora-41%2B-51A2DA?logo=fedora&logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.77%2B-000000?logo=rust&logoColor=white">
  <img alt="WebKitGTK" src="https://img.shields.io/badge/WebKitGTK-4.1-2C8EBB">
  <img alt="RPM" src="https://img.shields.io/badge/RPM-x86__64-red">
</p>

<p align="center">
  <a href="README.md">Français</a> · <a href="docs/en/guide.md">Full guide</a> · <a href="docs/en/plugins.md">Write a host plugin</a>
</p>

---

## Overview

**Cygnus Loader** is a full-screen game catalog browser and launcher for the
**PS5 on Fedora**. It reads the catalog of the **evoX CoreOS Pegasus Store**
export and downloads files from the links in that catalog. The look is that of
a modern console: full screen, smooth animations, featured covers.

The core is written in **Rust** (catalog, downloads, hosts, files) and the UI is
an animated **web page** inside a **Tauri 2** window (WebKitGTK 4.1).

## Screenshots

<p align="center">
  <img src="docs/screenshots/dashboard.png" width="820" alt="Dashboard">
</p>

| Catalog | Game page |
| --- | --- |
| ![Catalog](docs/screenshots/catalog.png) | ![Game page](docs/screenshots/detail.png) |

| Downloads | History |
| --- | --- |
| ![Downloads](docs/screenshots/downloads.png) | ![History](docs/screenshots/history.png) |

| Live dashboard | Settings |
| --- | --- |
| ![Live dashboard](docs/screenshots/dashboard-live.png) | ![Settings](docs/screenshots/settings.png) |

<p align="center">
  <img src="docs/screenshots/group.png" width="820" alt="titleId group: game, DLC and updates">
</p>

*`titleId` group: the game, its DLC and its updates on the game page.*

## Features

- **Catalog**: loaded on first start, then updated from the export. **Light**
  load by default (`catalogs/*.json`), **full catalog** on demand. Incremental
  update by comparing `generatedAt` in `index.json`; only changed files are
  downloaded again. Missing or unknown fields, unknown sources and new files
  are tolerated.
- **Display**: vertical cover grid, banner and screenshots on the game page,
  description, ratings, genres, publishers, date, size. Instant search and
  filters by category, source, NoPayStation type and genre, sort order,
  favorites only. Smooth transitions, animated hover and selection, fullscreen.
- **Image cache**: on disk (`~/.local/share/cygnus-loader/images`), with a clean
  fallback image when an image is missing or fails to load, including default
  Unsplash covers.
- **Dashboard**: entries per platform and per source, live download speed with
  a curve, active and finished downloads, downloaded size, free disk space,
  cache size, catalog state and generation date.
- **Downloads**: queue, pause, resume, cancel, retry, concurrent download limit
  (1 to 6), resume after interruption, segmented download when the host allows
  it, speed and remaining time, configurable destination folder, clean file
  names. Start from a catalog link or from a pasted URL. Button to open a link
  in the browser or a folder in the file manager.
- **Hosts as plugins**: `archive.org`, `zeus.dl.playstation.net`,
  `gs.ww.np.dl.playstation.net`, `raw.githubusercontent.com`, plus a generic
  HTTP plugin for every other host (no host is blocked). See
  [docs/en/plugins.md](docs/en/plugins.md).
- **titleId groups**: the game page shows the game, its DLC and its updates
  together, with an update badge (`hasUpdates`). Download all at once or pick
  each item; game, DLC and update are distinct.
- **Favorites and history**: favorites with a dedicated view and filter, full
  download history (game, link, date, size, folder, state). Everything stays on
  disk between runs.
- **13 languages**: English, French, Spanish, German, Italian, Brazilian
  Portuguese, Argentinian Spanish, Russian, Simplified Chinese, Japanese,
  Arabic, Turkish, Moroccan Arabic. Arabic is right-to-left.
- **Gamepad, keyboard, mouse**: spatial navigation, fullscreen, favorite.

## Installation

**One line** (Fedora 41 or newer):

```bash
curl -fsSL https://raw.githubusercontent.com/nexgen999/PS5-Fedora-Cygnus_loader/main/install.sh | bash
```

Then run `cygnus-loader` (or **Cygnus Loader** from the app menu).

- Files go to `~/.local`; no admin password is needed for the app files.
- Missing components are installed automatically (`pkexec` + `dnf`):
  **WebKitGTK 4.1**, **GTK 3**, `librsvg2`, `xdg-utils`. When compilation is
  needed, the script also installs the development packages, **Rust** (rustup,
  user folder) and **Node/npm**.
- The script uses the latest GitHub release when one exists. Otherwise it
  downloads the `main` branch and **builds** Cygnus Loader (Tauri 2).
- CI publishes `cygnus-loader-<version>.tar.gz`,
  `cygnus-loader-<version>-1.x86_64.rpm` and `SHA256SUMS` on a tag.

## Uninstall

```bash
curl -fsSL https://raw.githubusercontent.com/nexgen999/PS5-Fedora-Cygnus_loader/main/install.sh | bash -s -- --uninstall
```

Settings (`~/.config/cygnus-loader`), cache (`~/.local/share/cygnus-loader`)
and downloads (`~/Downloads/Cygnus-Loader`) are kept.

## Controls

| Action | Keyboard | Gamepad |
| --- | --- | --- |
| Move | Arrow keys | D-pad or left stick |
| Confirm | Enter or Space | A |
| Back / close | Escape or Backspace | B |
| Favorite | F | Y |
| Search | `/` | Select |
| Change view | click the sidebar | LB / RB |
| Fullscreen | F11 (top bar button) | X or Start |

## Project layout

```text
crates/cygnus-core/   Rust core: export, catalog, filters, downloads,
                      image cache, host plugins, local store, tests
src-tauri/            Tauri 2 shell: commands, state, events, window
src/                  web UI: modular HTML/CSS/JS, animations (GSAP),
                      icons (Lucide), local fonts, 13 languages, demo mode
app/                  icons, version.txt, .desktop file
install.sh            one-line install / uninstall
packaging/            release archive, RPM spec
.github/workflows/    Fedora CI on tag: build, archive, RPM, release
docs/                 guide (fr/en), plugin documentation, screenshots
```

## Development

```bash
npm ci
npm run dev                          # browser preview in demo mode (no Tauri)
npm run build                        # builds dist/ (web UI)
cargo test -p cygnus-core            # core, filters, plugins, HTTP tests
cargo build --release -p cygnus-loader   # Tauri binary (needs WebKitGTK 4.1)
```

Fedora build packages: `nodejs npm webkit2gtk4.1-devel gtk3-devel
librsvg2-devel openssl-devel libsoup3-devel gcc gcc-c++ make pkgconf-pkg-config`
and Rust via rustup.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
