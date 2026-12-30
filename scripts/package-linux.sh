#!/usr/bin/env bash
set -euo pipefail

# Builds and packages a portable Linux x86_64 archive (.zip) into dist/linux/
# containing the Flutter desktop bundle (`orcsync_app`, `lib/`, `data/`),
# the companion `orcsync-daemon` binary, and an `orcsync` launcher script.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DAEMON_BIN="$ROOT_DIR/orcsync-core/target/release/orcsync-daemon"
BUNDLE_DIR="$ROOT_DIR/orcsync-app/build/linux/x64/release/bundle"
DIST_DIR="$ROOT_DIR/dist/linux"

FORCE_REBUILD=0
for arg in "$@"; do
  case "$arg" in
    --rebuild) FORCE_REBUILD=1 ;;
    -h|--help)
      echo "Usage: $0 [--rebuild]"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      echo "Usage: $0 [--rebuild]" >&2
      exit 1
      ;;
  esac
done

VERSION="$(grep -E '^version[[:space:]]*=' "$ROOT_DIR/orcsync-core/Cargo.toml" | head -n 1 | sed -E 's/^version[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/')"
if ! echo "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z._-]+)?$'; then
  echo "Error: failed to parse valid version from orcsync-core/Cargo.toml (got: '$VERSION')" >&2
  exit 1
fi

ARCH="$(uname -m)"
PKG_DIR_NAME="ORCSync-${VERSION}"
ARCHIVE_NAME="ORCSync-${VERSION}.zip"
STAGE_PARENT="$(mktemp -d)"
trap 'rm -rf "$STAGE_PARENT"' EXIT
STAGE_DIR="$STAGE_PARENT/$PKG_DIR_NAME"
ARCHIVE_PATH="$DIST_DIR/$ARCHIVE_NAME"

needs_daemon_build=0
if [ "$FORCE_REBUILD" -eq 1 ] || [ ! -x "$DAEMON_BIN" ]; then
  needs_daemon_build=1
elif find "$ROOT_DIR/orcsync-core/src" "$ROOT_DIR/orcsync-core/Cargo.toml" "$ROOT_DIR/orcsync-core/Cargo.lock" -newer "$DAEMON_BIN" -print -quit | grep -q .; then
  needs_daemon_build=1
fi

if [ "$needs_daemon_build" -eq 1 ]; then
  echo "Building orcsync-daemon (release)..."
  (cd "$ROOT_DIR/orcsync-core" && cargo build --release --bin orcsync-daemon)
fi

needs_app_build=0
if [ "$FORCE_REBUILD" -eq 1 ] || [ ! -x "$BUNDLE_DIR/orcsync_app" ]; then
  needs_app_build=1
elif find "$ROOT_DIR/orcsync-app/lib" "$ROOT_DIR/orcsync-app/linux" "$ROOT_DIR/orcsync-app/assets" "$ROOT_DIR/orcsync-app/pubspec.yaml" -newer "$BUNDLE_DIR/orcsync_app" -print -quit | grep -q .; then
  needs_app_build=1
fi

if [ "$needs_app_build" -eq 1 ]; then
  echo "Building ORCSync App (Linux release)..."
  (cd "$ROOT_DIR/orcsync-app" && flutter build linux --release)
fi

rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR"

cp -a "$BUNDLE_DIR/." "$STAGE_DIR/"
cp -a "$DAEMON_BIN" "$STAGE_DIR/orcsync-daemon"
chmod 755 "$STAGE_DIR/orcsync_app" "$STAGE_DIR/orcsync-daemon"

if command -v readelf >/dev/null 2>&1; then
  for elf in "$STAGE_DIR/orcsync_app" "$STAGE_DIR/orcsync-daemon" "$STAGE_DIR"/lib/*.so; do
    [ -e "$elf" ] || continue
    if readelf -n "$elf" 2>/dev/null | grep -qE 'x86 ISA needed:.*x86-64-v[34]'; then
      echo "Error: $elf requires x86-64-v3/v4 ISA in .note.gnu.property, which breaks older x86_64 CPUs." >&2
      exit 1
    fi
  done
fi

cat > "$STAGE_DIR/orcsync" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export GDK_BACKEND="${GDK_BACKEND:-x11}"
export ORCSYNC_DAEMON_BIN="${ORCSYNC_DAEMON_BIN:-$DIR/orcsync-daemon}"
exec "$DIR/orcsync_app" "$@"
EOF
chmod 755 "$STAGE_DIR/orcsync"

cat > "$STAGE_DIR/README.txt" <<EOF
ORCSync ${VERSION} (Portable Linux ${ARCH})

Quick Start:
  ./orcsync

Optional flags:
  ./orcsync --display-name "My Desktop" --data-dir ~/.local/share/orcsync

Notes:
  - Both the GUI (orcsync_app) and background node (orcsync-daemon) are
    bundled in this directory. Running ./orcsync_app directly also detects
    ./orcsync-daemon automatically.
  - Requires GTK 3 runtime libraries (libgtk-3-0) on the host system.
EOF

mkdir -p "$DIST_DIR"
rm -f "$ARCHIVE_PATH" "${ARCHIVE_PATH}.sha256"
(cd "$STAGE_PARENT" && zip -ryq "$ARCHIVE_PATH" "$PKG_DIR_NAME")
(cd "$DIST_DIR" && sha256sum "$ARCHIVE_NAME" > "${ARCHIVE_NAME}.sha256")

echo "Packaged portable Linux archive:"
echo "  $ARCHIVE_PATH"
echo "  ${ARCHIVE_PATH}.sha256"
