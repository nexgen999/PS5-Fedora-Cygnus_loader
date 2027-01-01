# Journal des modifications

## 0.0.1 — 1er janvier 2027

Première version de **Cygnus Loader**, lanceur et navigateur de catalogue de
jeux PS5 pour Fedora (Tauri 2, Rust, WebKitGTK 4.1).

### Catalogue

- Lecture de l'export evoX CoreOS Pegasus Store (`index.json`,
  `catalogs/*.json`, `catalog_full.json`).
- Chargement léger par défaut, catalogue complet à la demande.
- Mise à jour incrémentale par comparaison de `generatedAt`.
- Tolérance aux champs absents ou inconnus, aux sources inconnues et aux
  nouveaux fichiers.
- Recherche instantanée, filtres catégorie / source / type NPS / genre, tri,
  filtre favoris.

### Interface

- Tableau de bord : compteurs par plateforme et par source, vitesse en direct
  avec courbe, téléchargements actifs et terminés, taille téléchargée, espace
  disque, cache, état et date du catalogue.
- Grille de jaquettes, fiche avec bannière, captures, description, notes,
  genres, éditeurs, date, taille.
- Regroupement par `titleId` : jeu, DLC, mises à jour, badge `hasUpdates`,
  téléchargement de tout ou d'une sélection.
- Favoris, historique, réglages, 13 langues, arabe de droite à gauche.
- Navigation clavier, manette et souris, plein écran.
- Cache d'images sur disque avec image de remplacement.

### Téléchargements

- File d'attente, pause, reprise, annulation, retry, simultanéité 1 à 6.
- Reprise après coupure, téléchargement segmenté quand l'hôte l'accepte.
- Vitesse, temps restant, dossier configurable, nom de fichier propre.
- URL collée à la main, ouverture dans le navigateur ou le gestionnaire de
  fichiers.

### Hôtes et installation

- Hôtes en plugins : Internet Archive, PlayStation (zeus et gs.ww), GitHub raw,
  plugin générique HTTP. Documentation dans `docs/fr/plugins.md`.
- Installation en une ligne (`install.sh`) avec composants système automatiques.
- Archive de release, paquet RPM et CI Fedora sur tag (`vX.Y.Z`).
- Tests Rust du parseur d'export, des filtres, des plugins, des téléchargements
  HTTP et du stockage local.

### Limites connues

- La compilation Tauri et le lancement sur la PS5 restent à vérifier sur Fedora.
- Pas encore de paquet AppImage.
