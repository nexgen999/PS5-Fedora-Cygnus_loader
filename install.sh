#!/usr/bin/env bash
# Installation de Cygnus Loader (Fedora, Tauri 2 / Rust / WebKitGTK 4.1).
#
# Une ligne :
#   curl -fsSL https://raw.githubusercontent.com/nexgen999/PS5-Fedora-Cygnus_loader/main/install.sh | bash
#
# Options : --source DIR | --uninstall | --no-deps | --skip-build | -h
# Seuls les fichiers de l'application sont copiés (pas la documentation).
set -euo pipefail

SLUG="cygnus-loader"
REPO="nexgen999/PS5-Fedora-Cygnus_loader"
BRANCH="main"
SIZES="48 64 128 256 512"

PREFIX="${CYGNUS_PREFIX:-$HOME/.local/opt/$SLUG}"
BIN_DIR="${CYGNUS_BIN_DIR:-$HOME/.local/bin}"
BIN="$BIN_DIR/$SLUG"
DESKTOP="${CYGNUS_DESKTOP:-$HOME/.local/share/applications/$SLUG.desktop}"
ICON_ROOT="${CYGNUS_ICON_ROOT:-$HOME/.local/share/icons/hicolor}"

SELF="${BASH_SOURCE[0]:-}"
SELF_DIR=""
if [ -n "$SELF" ] && [ -f "$SELF" ]; then
    SELF_DIR="$(cd "$(dirname "$SELF")" && pwd)"
fi

SOURCE="${CYGNUS_SOURCE:-}"
MODE="install"
INSTALL_DEPS=1
SKIP_BUILD=0
TMP_DIR=""

usage() {
    cat <<'EOF'
Usage : install.sh [options]

  --source DIR   dossier à installer : dépôt (compilation) ou archive (binaire déjà compilé)
                 (défaut : dossier local, dernière release GitHub, sinon la branche main)
  --uninstall    supprime l'application (garde les réglages, le cache et les téléchargements)
  --no-deps      n'installe aucun paquet système (WebKitGTK, GTK 3, Rust, Node…)
  --skip-build   n'essaie pas de compiler ; exige un binaire déjà présent
  -h, --help     affiche cette aide
EOF
}

cleanup() {
    if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
        rm -rf "$TMP_DIR"
    fi
}
trap cleanup EXIT

while [ $# -gt 0 ]; do
    case "$1" in
        --source)
            SOURCE="$(cd "$2" && pwd)"
            shift 2
            ;;
        --uninstall)
            MODE="uninstall"
            shift
            ;;
        --no-deps)
            INSTALL_DEPS=0
            shift
            ;;
        --skip-build)
            SKIP_BUILD=1
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "Option inconnue : $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

# ------------------------------------------------------------ désinstallation
if [ "$MODE" = "uninstall" ]; then
    rm -rf "$PREFIX"
    rm -f "$BIN" "$DESKTOP"
    for size in $SIZES; do
        rm -f "$ICON_ROOT/${size}x${size}/apps/$SLUG.png"
    done
    rm -f "$ICON_ROOT/scalable/apps/$SLUG.svg"
    gtk-update-icon-cache -f -t "$ICON_ROOT" >/dev/null 2>&1 || true
    update-desktop-database "$(dirname "$DESKTOP")" >/dev/null 2>&1 || true
    echo "Cygnus Loader désinstallé."
    echo "Les réglages (~/.config/$SLUG), le cache (~/.local/share/$SLUG) et les téléchargements (~/Downloads/Cygnus-Loader) sont conservés."
    exit 0
fi

# ------------------------------------------------------------ privilèges et paquets
run_privileged() {
    if [ "$(id -u)" -eq 0 ]; then
        "$@"
    elif command -v pkexec >/dev/null 2>&1; then
        pkexec "$@"
    elif command -v sudo >/dev/null 2>&1; then
        sudo "$@"
    else
        return 1
    fi
}

install_packages() {
    if ! command -v dnf >/dev/null 2>&1; then
        echo "dnf introuvable : installe les paquets Fedora manuellement : $*" >&2
        return 1
    fi
    if ! run_privileged dnf install -y "$@"; then
        echo "Installation des paquets impossible : $*" >&2
        return 1
    fi
}

install_runtime_deps() {
    [ "$INSTALL_DEPS" = "1" ] || return 0
    echo "Installation des composants système (WebKitGTK 4.1, GTK 3, xdg-utils)…"
    install_packages webkit2gtk4.1 gtk3 librsvg2 xdg-utils || {
        echo "Attention : certaines dépendances manquent encore." >&2
        echo "Sous Fedora : sudo dnf install webkit2gtk4.1 gtk3 librsvg2 xdg-utils" >&2
    }
}

ensure_cargo() {
    if command -v cargo >/dev/null 2>&1; then
        return 0
    fi
    if [ -x "$HOME/.cargo/bin/cargo" ]; then
        export PATH="$HOME/.cargo/bin:$PATH"
        return 0
    fi
    if [ "$INSTALL_DEPS" != "1" ]; then
        echo "Rust (cargo) est nécessaire pour compiler. Relance sans --no-deps ou installe rustup." >&2
        return 1
    fi
    echo "Installation de Rust (rustup, dossier utilisateur)…"
    if ! command -v curl >/dev/null 2>&1; then
        echo "curl est nécessaire pour installer Rust." >&2
        return 1
    fi
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    export PATH="$HOME/.cargo/bin:$PATH"
    command -v cargo >/dev/null 2>&1
}

build_from_source() {
    local src="$1"
    if [ "$INSTALL_DEPS" = "1" ]; then
        echo "Installation des outils de compilation (WebKitGTK 4.1 dev, GTK 3 dev, Node, GCC, rpm)…"
        install_packages webkit2gtk4.1-devel gtk3-devel librsvg2-devel openssl-devel libsoup3-devel \
            gcc gcc-c++ make pkgconf-pkg-config tar gzip curl xdg-utils nodejs npm || true
    fi
    if ! command -v npm >/dev/null 2>&1; then
        echo "npm est nécessaire pour construire l'interface. Relance sans --no-deps ou installe nodejs npm." >&2
        return 1
    fi
    ensure_cargo || return 1
    echo "Construction de l'interface web…"
    (
        cd "$src"
        npm ci --no-audit --no-fund || npm install --no-audit --no-fund
        npm run build
    )
    echo "Compilation de Cygnus Loader (Rust + Tauri 2)…"
    (cd "$src" && cargo build --release -p "$SLUG")
}

# ------------------------------------------------------------ source
if [ -z "$SOURCE" ]; then
    for candidate in "$SELF_DIR" "$PWD"; do
        if [ -n "$candidate" ] && [ -f "$candidate/Cargo.toml" ] && [ -f "$candidate/package.json" ]; then
            SOURCE="$candidate"
            break
        fi
        if [ -n "$candidate" ] && [ -x "$candidate/$SLUG" ] && [ -d "$candidate/icons" ]; then
            SOURCE="$candidate"
            break
        fi
    done
fi

if [ -z "$SOURCE" ]; then
    if ! command -v curl >/dev/null 2>&1; then
        echo "curl est nécessaire pour l'installation en ligne." >&2
        exit 1
    fi
    TMP_DIR="$(mktemp -d)"
    echo "Téléchargement de la dernière version…"
    if curl -fsSL "https://github.com/$REPO/releases/latest/download/$SLUG-latest.tar.gz" -o "$TMP_DIR/$SLUG.tar.gz" 2>/dev/null; then
        tar -xzf "$TMP_DIR/$SLUG.tar.gz" -C "$TMP_DIR"
    else
        echo "Release introuvable : téléchargement de la branche $BRANCH (compilation locale)…"
        curl -fsSL "https://github.com/$REPO/archive/refs/heads/$BRANCH.tar.gz" -o "$TMP_DIR/src.tar.gz"
        tar -xzf "$TMP_DIR/src.tar.gz" -C "$TMP_DIR"
    fi
    # Dépôt source : dossier avec Cargo.toml, package.json et src-tauri/.
    while IFS= read -r candidate; do
        dir="$(dirname "$candidate")"
        if [ -f "$dir/package.json" ] && [ -d "$dir/src-tauri" ]; then
            SOURCE="$dir"
            break
        fi
    done < <(find "$TMP_DIR" -maxdepth 5 -type f -name Cargo.toml -print 2>/dev/null)
    # Archive de release : binaire « cygnus-loader » avec un dossier icons/.
    if [ -z "$SOURCE" ]; then
        while IFS= read -r candidate; do
            dir="$(dirname "$candidate")"
            if [ -d "$dir/icons" ]; then
                SOURCE="$dir"
                break
            fi
        done < <(find "$TMP_DIR" -maxdepth 5 -type f -name "$SLUG" -perm -u+x -print 2>/dev/null)
    fi
fi

if [ -z "$SOURCE" ] || [ ! -d "$SOURCE" ]; then
    echo "Source invalide : dossier introuvable." >&2
    exit 1
fi

# ------------------------------------------------------------ binaire ou compilation
BINARY=""
if [ -x "$SOURCE/$SLUG" ] && [ ! -f "$SOURCE/Cargo.toml" ]; then
    BINARY="$SOURCE/$SLUG"
fi

if [ -z "$BINARY" ]; then
    if [ ! -f "$SOURCE/Cargo.toml" ] || [ ! -f "$SOURCE/package.json" ]; then
        echo "Source invalide : ni binaire « $SLUG », ni dépôt à compiler." >&2
        exit 1
    fi
    if [ -x "$SOURCE/target/release/$SLUG" ] && [ "${CYGNUS_REBUILD:-0}" != "1" ]; then
        echo "Binaire déjà compilé trouvé : $SOURCE/target/release/$SLUG"
        echo "(Relance avec CYGNUS_REBUILD=1 pour forcer la recompilation.)"
        BINARY="$SOURCE/target/release/$SLUG"
        # S'assure que l'interface web est à jour si Node est disponible.
        if command -v npm >/dev/null 2>&1; then
            (cd "$SOURCE" && npm run build >/dev/null 2>&1) || true
        fi
    else
        if [ "$SKIP_BUILD" = "1" ]; then
            echo "Aucun binaire compilé dans $SOURCE. Relance sans --skip-build." >&2
            exit 1
        fi
        build_from_source "$SOURCE"
        BINARY="$SOURCE/target/release/$SLUG"
    fi
fi

if [ ! -x "$BINARY" ]; then
    echo "Binaire introuvable après compilation : $BINARY" >&2
    exit 1
fi

install_runtime_deps

# ------------------------------------------------------------ copie
echo "Installation dans $PREFIX…"

stop_running_instances() {
    local target dir pid arg real
    target="$(readlink -f "$PREFIX/$SLUG" 2>/dev/null || printf '%s' "$PREFIX/$SLUG")"
    for dir in /proc/[0-9]*; do
        pid="${dir#/proc/}"
        [ "$pid" = "$$" ] && continue
        [ -r "$dir/cmdline" ] || continue
        [ "$(stat -c %u "$dir" 2>/dev/null || echo 1)" = "$(id -u)" ] || continue
        while IFS= read -r -d '' arg; do
            case "$arg" in
                *"$SLUG"*)
                    case "$arg" in
                        /*) real="$(readlink -f "$arg" 2>/dev/null || true)" ;;
                        *) real="$(readlink -f "$dir/cwd/$arg" 2>/dev/null || true)" ;;
                    esac
                    if [ "$real" = "$target" ]; then
                        kill "$pid" 2>/dev/null || true
                        break
                    fi
                    ;;
            esac
        done < "$dir/cmdline" 2>/dev/null || true
    done
}
stop_running_instances
sleep 0.3

NEW="$PREFIX.new.$$"
rm -rf "$NEW"
install -d -m 0755 "$NEW"
install -m 0755 "$BINARY" "$NEW/$SLUG"

# L'interface est intégrée au binaire Tauri ; on copie aussi dist/ et les icônes quand ils existent.
SRC_ROOT="$SOURCE"
if [ -f "$SOURCE/Cargo.toml" ]; then
    SRC_ROOT="$SOURCE"
fi
if [ -d "$SRC_ROOT/dist" ]; then
    cp -a "$SRC_ROOT/dist" "$NEW/dist"
    rm -f "$NEW/dist/"*.tar.gz "$NEW/dist/"*.rpm "$NEW/dist/SHA256SUMS" 2>/dev/null || true
fi
if [ -d "$SRC_ROOT/icons" ]; then
    cp -a "$SRC_ROOT/icons" "$NEW/icons"
elif [ -d "$SRC_ROOT/app/icons" ]; then
    cp -a "$SRC_ROOT/app/icons" "$NEW/icons"
fi
for name in version.txt "$SLUG.desktop"; do
    if [ -f "$SRC_ROOT/$name" ]; then
        install -m 0644 "$SRC_ROOT/$name" "$NEW/$name"
    elif [ -f "$SRC_ROOT/app/$name" ]; then
        install -m 0644 "$SRC_ROOT/app/$name" "$NEW/$name"
    fi
done
for name in CHANGELOG.md CHANGELOG_en.md LICENSE; do
    if [ -f "$SRC_ROOT/$name" ]; then
        install -m 0644 "$SRC_ROOT/$name" "$NEW/$name"
    fi
done
if [ -n "$SELF" ] && [ -f "$SELF" ]; then
    install -m 0755 "$SELF" "$NEW/install.sh"
elif [ -f "$SRC_ROOT/install.sh" ]; then
    install -m 0755 "$SRC_ROOT/install.sh" "$NEW/install.sh"
fi
rm -rf "$PREFIX"
install -d -m 0755 "$(dirname "$PREFIX")"
mv "$NEW" "$PREFIX"

# ------------------------------------------------------------ lanceur, menu, icônes
install -d -m 0755 "$BIN_DIR"
ln -sf "$PREFIX/$SLUG" "$BIN"

install -d -m 0755 "$(dirname "$DESKTOP")"
if [ -f "$PREFIX/$SLUG.desktop" ]; then
    sed "s|^Exec=.*|Exec=$BIN %U|" "$PREFIX/$SLUG.desktop" > "$DESKTOP"
    chmod 0644 "$DESKTOP"
else
    cat > "$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Name=Cygnus Loader
Comment=Launcher et navigateur de catalogue de jeux PS5
Exec=$BIN %U
Icon=$SLUG
Terminal=false
Categories=Game;Utility;
StartupNotify=true
EOF
fi

for size in $SIZES; do
    if [ -f "$PREFIX/icons/$size/$SLUG.png" ]; then
        install -Dm0644 "$PREFIX/icons/$size/$SLUG.png" "$ICON_ROOT/${size}x${size}/apps/$SLUG.png"
    fi
done
if [ -f "$PREFIX/icons/$SLUG.svg" ]; then
    install -Dm0644 "$PREFIX/icons/$SLUG.svg" "$ICON_ROOT/scalable/apps/$SLUG.svg"
fi
gtk-update-icon-cache -f -t "$ICON_ROOT" >/dev/null 2>&1 || true
update-desktop-database "$(dirname "$DESKTOP")" >/dev/null 2>&1 || true

VERSION="$(tr -d '[:space:]' < "$PREFIX/version.txt" 2>/dev/null || echo "0.0.1")"
echo ""
echo "Cygnus Loader $VERSION est installé."
echo "Lance l'application : $BIN"
echo "Ou depuis le menu des applications : Cygnus Loader"
echo "Désinstallation : $PREFIX/install.sh --uninstall"
echo "Au premier lancement, les composants manquants sont vérifiés automatiquement."
