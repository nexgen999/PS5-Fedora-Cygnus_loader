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
  <a href="README_en.md">English</a> · <a href="docs/fr/guide.md">Guide complet</a> · <a href="docs/fr/plugins.md">Écrire un plugin d'hôte</a>
</p>

---

## Présentation

**Cygnus Loader** est un lanceur et navigateur de catalogue de jeux pour la
**PS5 sous Fedora**. Il lit le catalogue du store
**evoX CoreOS Pegasus Store** et télécharge les fichiers depuis les liens de ce
catalogue.

L'interface a l'air d'une console moderne : plein écran, animations fluides,
jaquettes mises en avant. Le cœur est écrit en **Rust** (catalogue,
téléchargements, hôtes, fichiers) et l'affichage est une **page web** animée
dans une fenêtre **Tauri 2** (WebKitGTK 4.1).

## Captures d'écran

<p align="center">
  <img src="docs/screenshots/dashboard.png" width="820" alt="Tableau de bord">
</p>

| Catalogue | Fiche d'un jeu |
| --- | --- |
| ![Catalogue](docs/screenshots/catalog.png) | ![Fiche](docs/screenshots/detail.png) |

| Téléchargements | Historique |
| --- | --- |
| ![Téléchargements](docs/screenshots/downloads.png) | ![Historique](docs/screenshots/history.png) |

| Tableau de bord en direct | Réglages |
| --- | --- |
| ![Tableau de bord en direct](docs/screenshots/dashboard-live.png) | ![Réglages](docs/screenshots/settings.png) |

<p align="center">
  <img src="docs/screenshots/group.png" width="820" alt="Groupe titleId : jeu, DLC et mises à jour">
</p>

*Groupe `titleId` : le jeu, ses DLC et ses mises à jour sur la fiche d'un jeu.*

Ces captures viennent de l'interface réelle, ouverte dans un navigateur avec
le mode démo (données d'exemple). Les images brutes sont dans
`docs/screenshots/`.

## Fonctions

- **Catalogue** : chargement au premier démarrage, puis mise à jour depuis
  l'export. Chargement **léger** par défaut (morceaux `catalogs/*.json`),
  **catalogue complet** à la demande. Mise à jour incrémentale en comparant
  `generatedAt` de `index.json` et en ne retéléchargeant que les fichiers
  modifiés. Les champs absents ou inconnus, les sources inconnues et les
  nouveaux fichiers sont tolérés.
- **Affichage** : grille de jaquettes verticales, bannière et captures sur la
  page d'un jeu, description, notes, genres, éditeurs, date, taille.
  Recherche instantanée et filtres par catégorie, source, type NoPayStation et
  genre, tri, favoris seulement. Transitions douces, survol et sélection
  animés, plein écran.
- **Cache d'images** : sur disque (`~/.local/share/cygnus-loader/images`),
  avec repli propre (image de remplacement) si l'image manque ou ne charge pas,
  y compris pour les jaquettes Unsplash par défaut.
- **Tableau de bord** : nombre d'entrées par plateforme et par source, vitesse
  de téléchargement en direct avec courbe, téléchargements actifs et terminés,
  taille téléchargée, espace disque libre, taille du cache, état et date du
  catalogue.
- **Téléchargements** : file d'attente, pause, reprise, annulation, retry,
  limite de téléchargements simultanés (1 à 6), reprise après coupure,
  téléchargement segmenté quand l'hôte l'accepte, vitesse et temps restant,
  dossier de destination configurable, nom de fichier propre. Départ depuis un
  lien du catalogue ou depuis une URL collée à la main. Bouton pour ouvrir un
  lien dans le navigateur ou un dossier dans le gestionnaire de fichiers.
- **Hôtes en plugins** : `archive.org`, `zeus.dl.playstation.net`,
  `gs.ww.np.dl.playstation.net`, `raw.githubusercontent.com`, plus un plugin
  générique HTTP pour tous les autres hôtes (aucun hôte n'est bloqué). Voir
  [docs/fr/plugins.md](docs/fr/plugins.md).
- **Groupes titleId** : sur la page d'un jeu, le jeu, ses DLC et ses mises à
  jour sont regroupés. Un badge signale une mise à jour disponible
  (`hasUpdates`). On peut tout télécharger ou choisir chaque élément, et
  distinguer jeu, DLC et mise à jour.
- **Favoris et historique** : favoris avec vue dédiée et filtre, historique
  complet des téléchargements (jeu, lien, date, taille, dossier, état). Tout
  reste sur le disque entre deux lancements.
- **13 langues** : français, anglais, espagnol, allemand, italien, portugais du
  Brésil, espagnol d'Argentine, russe, chinois simplifié, japonais, arabe, turc,
  arabe du Maroc. L'arabe s'affiche de droite à gauche.
- **Manette, clavier, souris** : navigation spatiale, plein écran, favori.

## Installation

**Une seule ligne** (Fedora 41 ou plus récent) :

```bash
curl -fsSL https://raw.githubusercontent.com/nexgen999/PS5-Fedora-Cygnus_loader/main/install.sh | bash
```

Puis lance l'application : `cygnus-loader` (ou depuis le menu : **Cygnus Loader**).

- L'installation se fait dans `~/.local`, **sans mot de passe admin** pour les
  fichiers de l'application.
- Les composants manquants sont installés automatiquement (`pkexec` + `dnf`) :
  **WebKitGTK 4.1**, **GTK 3**, `librsvg2`, `xdg-utils`. S'il faut compiler,
  le script installe aussi les paquets de développement, **Rust** (via rustup,
  dans le dossier utilisateur) et **Node/npm**.
- Le script prend la dernière release GitHub s'il y en a une. Sinon, il
  télécharge la branche `main` et **compile** Cygnus Loader (Tauri 2).
- Paquets fournis par la CI sur un tag : `cygnus-loader-<version>.tar.gz`,
  `cygnus-loader-<version>-1.x86_64.rpm` et `SHA256SUMS`.
- Seuls les fichiers de l'application sont copiés : binaire, interface, icônes,
  version, licence et changelogs. Jamais la documentation ni les captures.

## Désinstallation

```bash
curl -fsSL https://raw.githubusercontent.com/nexgen999/PS5-Fedora-Cygnus_loader/main/install.sh | bash -s -- --uninstall
```

ou, si l'application est déjà installée :

```bash
~/.local/opt/cygnus-loader/install.sh --uninstall
```

Les réglages (`~/.config/cygnus-loader`), le cache (`~/.local/share/cygnus-loader`)
et les téléchargements (`~/Téléchargements/Cygnus-Loader` ou `~/Downloads/Cygnus-Loader`)
sont conservés.

## Commandes

| Action | Clavier | Manette |
| --- | --- | --- |
| Se déplacer | Flèches | Croix ou stick gauche |
| Valider | Entrée ou Espace | A |
| Retour / fermer | Échap ou Retour arrière | B |
| Favori | F | Y |
| Rechercher | `/` | Select |
| Changer de page | clic sur la barre latérale | LB / RB |
| Plein écran | F11 (bouton en haut) | X ou Start |

## Dossiers

| Contenu | Emplacement |
| --- | --- |
| Réglages, favoris, historique | `~/.config/cygnus-loader/store.json` |
| Catalogue téléchargé | `~/.local/share/cygnus-loader/catalog/` |
| Cache d'images | `~/.local/share/cygnus-loader/images/` |
| État de la file (reprise après coupure) | `~/.local/share/cygnus-loader/downloads/` |
| Fichiers téléchargés (par défaut) | `~/Téléchargements/Cygnus-Loader` (modifiable) |
| Installation | `~/.local/opt/cygnus-loader` |

## Structure du projet

```text
crates/cygnus-core/   cœur Rust : export, catalogue, filtres, téléchargements,
                      cache d'images, hôtes en plugins, stockage local, tests
src-tauri/            coquille Tauri 2 : commandes, état, événements, fenêtre
src/                  interface web : HTML/CSS/JS modulaire, animations (GSAP),
                      icônes (Lucide), polices locales, 13 langues, mode démo
app/                  icônes, version.txt, fichier .desktop
install.sh            installation / désinstallation en une ligne
packaging/            archive de release, spec RPM
.github/workflows/    CI Fedora sur tag : compilation, archive, RPM, release
docs/                 guide (fr/en), documentation des plugins, captures
```

## Développement

Prérequis Fedora :

```bash
sudo dnf install nodejs npm webkit2gtk4.1-devel gtk3-devel librsvg2-devel \
  openssl-devel libsoup3-devel gcc gcc-c++ make pkgconf-pkg-config
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

```bash
npm ci                 # dépendances de l'interface
npm run dev            # aperçu navigateur en mode démo (sans Tauri)
npm run build          # construit dist/ (interface)
cargo test -p cygnus-core          # tests du cœur, des filtres, des plugins, HTTP
cargo build --release -p cygnus-loader   # binaire Tauri (nécessite WebKitGTK 4.1)
cargo tauri dev        # fenêtre Tauri en développement (si cargo-tauri est installé)
```

Le mode démo du navigateur (`npm run dev`) utilise `src/demo.js` et
`src/demo-data.json`. Il n'est **pas** inclus dans le build de production.

## Licence

GPL-3.0-or-later. Voir [LICENSE](LICENSE).
