#!/usr/bin/env bash
set -euo pipefail

# Builds and packages a portable Linux x86_64 archive (.tar.gz) containing
# the Flutter desktop bundle (`orcsync_app`, `lib/`, `data/`), the companion
# `orcsync-daemon` binary, and an `orcsync` launcher script.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DAEMON_BIN="$ROOT_DIR/orcsync-core/target/release/orcsync-daemon"
BUNDLE_DIR="$ROOT_DIR/orcsync-app/build/linux/x64/release/bundle"
DIST_DIR="$ROOT_DIR/dist"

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

VERSION="$(grep -E '^version\s*=' "$ROOT_DIR/orcsync-core/Cargo.toml" | head -n 1 | sed -E 's/^version\s*=\s*"([^"]+)".*/\1/')"
if [ -z "$VERSION" ]; then
  VERSION="0.0.0"
fi

ARCH="$(uname -m)"
PKG_NAME="orcsync-${VERSION}-linux-${ARCH}"
STAGE_DIR="$DIST_DIR/$PKG_NAME"
ARCHIVE_PATH="$DIST_DIR/${PKG_NAME}.tar.gz"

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

rm -f "$ARCHIVE_PATH" "${ARCHIVE_PATH}.sha256"
tar -C "$DIST_DIR" -czf "$ARCHIVE_PATH" "$PKG_NAME"
(cd "$DIST_DIR" && sha256sum "${PKG_NAME}.tar.gz" > "${PKG_NAME}.tar.gz.sha256")

echo "Packaged portable Linux archive:"
echo "  $ARCHIVE_PATH"
echo "  ${ARCHIVE_PATH}.sha256"
