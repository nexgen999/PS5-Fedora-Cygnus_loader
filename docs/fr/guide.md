# Guide de Cygnus Loader

Cygnus Loader lit le catalogue du store **evoX CoreOS Pegasus Store** et
télécharge les fichiers depuis les liens du catalogue. Ce guide présente
l'installation, les écrans et les réglages.

## 1. Installation

Fedora 41 ou plus récent.

```bash
curl -fsSL https://raw.githubusercontent.com/nexgen999/PS5-Fedora-Cygnus_loader/main/install.sh | bash
```

Options utiles :

| Commande | Effet |
| --- | --- |
| `install.sh` | installe la dernière release, sinon compile la branche `main` |
| `install.sh --source DIR` | installe depuis un dossier local (archive ou dépôt) |
| `install.sh --no-deps` | n'installe aucun paquet système |
| `install.sh --skip-build` | exige un binaire déjà compilé |
| `install.sh --uninstall` | désinstalle l'application |

L'application est copiée dans `~/.local/opt/cygnus-loader`, avec un lien
`~/.local/bin/cygnus-loader`, une entrée de menu et les icônes.

Au premier lancement, l'application vérifie le catalogue : s'il n'est pas
encore présent, elle télécharge le **catalogue léger** depuis l'export.

Les composants nécessaires (WebKitGTK 4.1, GTK 3, `librsvg2`, `xdg-utils`,
et pour compiler : paquets `-devel`, Rust, Node/npm) sont installés
automatiquement par `install.sh` avec `pkexec` + `dnf`. Une release RPM déclare
aussi ces dépendances.

### Désinstallation

```bash
~/.local/opt/cygnus-loader/install.sh --uninstall
```

Les réglages, le cache et les téléchargements sont conservés.

## 2. Écrans

### Accueil (tableau de bord)

- Jaquettes et bannières mises en avant, qui tournent automatiquement.
- Compteurs : entrées totales, jeux principaux, fichiers NPS, catégories.
- Vitesse de téléchargement en direct avec courbe.
- Téléchargements actifs et terminés, taille téléchargée.
- Espace disque libre sur le disque de destination, taille du cache d'images.
- Répartition par plateforme et par source.
- État du catalogue : mode (léger ou complet), date `generatedAt`, nombre
  d'entrées, état de mise à jour.

### Catalogue

- Recherche instantanée : titre, identifiant, `titleId`, éditeur, genre.
- Filtres : catégorie (PS5, PS4, PS3, Homebrew, PSV, PSP, PSX, PSM), source
  (`catalogSource`), type NoPayStation (jeu, DLC, mise à jour, autre), genre.
  Les filtres correspondent aux facettes du catalogue chargé.
- Tri : date récente ou ancienne, titre A→Z ou Z→A, note, taille.
- Bouton **Favoris seulement** avec le nombre de favoris.
- Le bouton de mode charge le **catalogue complet** (tous les fichiers de
  `index.json`) ou revient au chargement léger.
- Bouton de mise à jour : compare `generatedAt`, puis ne télécharge que les
  fichiers modifiés.
- Les jaquettes par défaut Unsplash et les images manquantes sont remplacées
  par une image locale.

### Fiche d'un jeu

- Bannière, jaquette, titre, badges (catégorie, source, type NPS, mise à jour).
- Description sans balises HTML, note, Metacritic, genres, éditeurs,
  développeurs, date de sortie, taille, `titleId`, identifiant.
- Captures d'écran (galerie plein écran au clic).
- Liens du catalogue : type, taille, version, hôte. Chaque lien a un bouton
  **Télécharger**, un bouton **Copier** et un bouton **Ouvrir dans le
  navigateur**.
- **Groupe titleId** : le jeu, ses DLC et ses mises à jour sont affichés
  ensemble. Chaque ligne indique GAME, UPDATE ou DLC. Un badge **Mise à jour
  disponible** apparaît quand `hasUpdates` est vrai. On peut cocher chaque
  élément puis **Télécharger la sélection**, ou **Tout télécharger**.
- Bouton favori (étoile ou touche F / bouton Y).

### Favoris

Vue dédiée avec recherche et retrait rapide. Les favoris sont enregistrés dans
`~/.config/cygnus-loader/store.json`.

### Téléchargements

- Formulaire : URL à coller, nom du fichier (facultatif).
- Chaque ligne : nom, titre, hôte, destination, barre de progression, taille
  reçue, vitesse, temps restant, état.
- Actions : pause, reprise, annuler, réessayer (retry), retirer, vider les
  terminés.
- Les téléchargements interrompus par une coupure ou un arrêt de l'application
  sont repris au lancement suivant, avec `Range` quand l'hôte l'accepte.
- Téléchargement segmenté (plusieurs plages en parallèle) si le réglage est
  activé et si l'hôte renvoie `Accept-Ranges` avec une taille connue.
- Limite de simultanéité : 1 à 6 (réglage).

### Historique

Chaque téléchargement terminé, échoué ou annulé est enregistré : jeu ou nom,
lien, date, taille, dossier, état, hôte, message d'erreur. Recherche, retrait
d'une ligne, vidage complet avec confirmation.

### Réglages

| Carte | Réglages |
| --- | --- |
| Téléchargements | dossier de destination (champ ou sélecteur), simultanéité, segmenté |
| Catalogue | adresse de base de l'export, mise à jour automatique au démarrage, état |
| Cache | taille, vider le cache d'images (confirmation) |
| Interface | langue (13 langues + automatique), plein écran |
| Plugins | liste des hôtes détectés et du plugin générique, documentation |
| À propos | version, dépôt, licence |

## 3. Clavier et manette

| Action | Clavier | Manette |
| --- | --- | --- |
| Se déplacer | Flèches | Croix ou stick gauche |
| Valider | Entrée ou Espace | A |
| Retour / fermer | Échap ou Retour arrière | B |
| Favori | F | Y |
| Rechercher | `/` | Select |
| Page précédente / suivante | barre latérale | LB / RB |
| Plein écran | F11 | X ou Start |

Depuis la barre latérale, la flèche droite entre dans la page (première
carte ou premier contrôle). Dans une liste, le focus est visible et animé.

## 4. Dossiers et fichiers

| Contenu | Emplacement |
| --- | --- |
| Réglages, favoris, historique | `~/.config/cygnus-loader/store.json` |
| Catalogue | `~/.local/share/cygnus-loader/catalog/` |
| Cache d'images | `~/.local/share/cygnus-loader/images/` |
| File et reprise | `~/.local/share/cygnus-loader/downloads/` |
| Téléchargements | `~/Téléchargements/Cygnus-Loader` (par défaut) |

## 5. Export du store

- Point d'entrée : `https://nexgen999.github.io/evoX-CoreOS_Pegasus-Store/export/`
- `index.json` donne `schemaVersion`, `generatedAt`, `totals`, `categories`,
  `counts` et `files[]`.
- Mode léger : fichiers `catalogs/base-*.json` et `catalogs/nps-*.json`.
- Mode complet : `catalog_full.json` (ou `.gz`).
- Une entrée inconnue ou un fichier inconnu n'arrête jamais l'application :
  les champs manquants prennent une valeur neutre, les sources inconnues
  apparaissent telles quelles dans le filtre Source.
- Une adresse d'export personnalisée peut être saisie dans **Réglages →
  Catalogue** (elle doit se terminer par `/`).

## 6. Dépannage

- **La fenêtre ne s'ouvre pas** : vérifie `webkit2gtk4.1` et `gtk3` :
  `sudo dnf install webkit2gtk4.1 gtk3 librsvg2 xdg-utils`.
- **Compilation** : installe les paquets `-devel` listés dans le README.
- **Catalogue vide** : vérifie la connexion, puis relance la mise à jour dans
  Réglages → Catalogue.
- **Image manquante** : une image de remplacement s'affiche ; le cache se vide
  dans Réglages → Cache.
- **Téléchargement en erreur** : la ligne indique le message de l'hôte ; utilise
  **Réessayer** ou essaie un autre miroir dans la fiche.
