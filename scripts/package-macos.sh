#!/usr/bin/env bash
set -euo pipefail

# Builds and packages a portable macOS .app archive (.zip) into dist/macos/
# containing ORCSync.app with the companion `orcsync-daemon` binary bundled
# inside `ORCSync.app/Contents/MacOS/orcsync-daemon`.
#
# Must be run on macOS with Xcode and Flutter macOS desktop support available.

if [ "$(uname -s)" != "Darwin" ]; then
  echo "Error: scripts/package-macos.sh must be run on macOS (detected $(uname -s))." >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist/macos"
APP_BUNDLE="$ROOT_DIR/orcsync-app/build/macos/Build/Products/Release/ORCSync.app"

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

export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-12.0}"

INSTALLED_TARGETS="$(rustup target list --installed || true)"
HAS_ARM64=0
HAS_X64=0
if echo "$INSTALLED_TARGETS" | grep -qx 'aarch64-apple-darwin'; then HAS_ARM64=1; fi
if echo "$INSTALLED_TARGETS" | grep -qx 'x86_64-apple-darwin'; then HAS_X64=1; fi

STAGE_PARENT="$(mktemp -d)"
trap 'rm -rf "$STAGE_PARENT"' EXIT

PKG_DIR_NAME="ORCSync-${VERSION}"
STAGE_DIR="$STAGE_PARENT/$PKG_DIR_NAME"
mkdir -p "$STAGE_DIR"

DAEMON_STAGE_BIN="$STAGE_PARENT/orcsync-daemon"

if [ "$HAS_ARM64" -eq 1 ] && [ "$HAS_X64" -eq 1 ]; then
  ARM_BIN="$ROOT_DIR/orcsync-core/target/aarch64-apple-darwin/release/orcsync-daemon"
  X64_BIN="$ROOT_DIR/orcsync-core/target/x86_64-apple-darwin/release/orcsync-daemon"
  echo "Building universal orcsync-daemon (aarch64-apple-darwin + x86_64-apple-darwin)..."
  (cd "$ROOT_DIR/orcsync-core" && cargo build --release --bin orcsync-daemon --target aarch64-apple-darwin)
  (cd "$ROOT_DIR/orcsync-core" && cargo build --release --bin orcsync-daemon --target x86_64-apple-darwin)
  lipo -create -output "$DAEMON_STAGE_BIN" "$ARM_BIN" "$X64_BIN"
  ARCH_LABEL="universal"
else
  HOST_BIN="$ROOT_DIR/orcsync-core/target/release/orcsync-daemon"
  needs_daemon=0
  if [ "$FORCE_REBUILD" -eq 1 ] || [ ! -x "$HOST_BIN" ]; then
    needs_daemon=1
  elif find "$ROOT_DIR/orcsync-core/src" "$ROOT_DIR/orcsync-core/Cargo.toml" "$ROOT_DIR/orcsync-core/Cargo.lock" -newer "$HOST_BIN" -print -quit | grep -q .; then
    needs_daemon=1
  fi
  if [ "$needs_daemon" -eq 1 ]; then
    echo "Building orcsync-daemon (release, host architecture)..."
    (cd "$ROOT_DIR/orcsync-core" && cargo build --release --bin orcsync-daemon)
  fi
  cp -f "$HOST_BIN" "$DAEMON_STAGE_BIN"
  ARCH_LABEL="$(uname -m)"
fi

needs_app=0
if [ "$FORCE_REBUILD" -eq 1 ] || [ ! -d "$APP_BUNDLE" ]; then
  needs_app=1
elif find "$ROOT_DIR/orcsync-app/lib" "$ROOT_DIR/orcsync-app/macos" "$ROOT_DIR/orcsync-app/assets" "$ROOT_DIR/orcsync-app/pubspec.yaml" -newer "$APP_BUNDLE" -print -quit | grep -q .; then
  needs_app=1
fi

if [ "$needs_app" -eq 1 ]; then
  echo "Building ORCSync.app (macOS release)..."
  (cd "$ROOT_DIR/orcsync-app" && flutter build macos --release)
fi

if [ ! -d "$APP_BUNDLE" ]; then
  echo "Error: expected macOS bundle not found at $APP_BUNDLE" >&2
  exit 1
fi

STAGED_APP="$STAGE_DIR/ORCSync.app"
ditto "$APP_BUNDLE" "$STAGED_APP"
cp -f "$DAEMON_STAGE_BIN" "$STAGED_APP/Contents/MacOS/orcsync-daemon"
chmod 755 "$STAGED_APP/Contents/MacOS/orcsync-daemon"

# Re-sign the modified app bundle ad-hoc so Apple Silicon macOS accepts the
# embedded orcsync-daemon binary without code-signature invalidation.
codesign --force --deep --sign - "$STAGED_APP"

cat > "$STAGE_DIR/README.txt" <<EOF
ORCSync ${VERSION} (Portable macOS ${ARCH_LABEL})

Quick Start:
  Move ORCSync.app anywhere (e.g. Applications or Desktop) and open it.

Notes:
  - Self-contained bundle: ORCSync.app includes the Flutter UI and the
    companion orcsync-daemon binary under ORCSync.app/Contents/MacOS/.
  - Requires macOS 12.0 or later with no external dependencies.
  - Because this build is not Apple Developer notarized, if macOS Gatekeeper
    blocks the first launch, right-click ORCSync.app -> Open, or run:
      xattr -cr /path/to/ORCSync.app
  - Data is stored under ~/Library/Application Support/orcsync by default.
EOF

ARCHIVE_NAME="ORCSync-${VERSION}-macos-${ARCH_LABEL}.zip"
ARCHIVE_PATH="$DIST_DIR/$ARCHIVE_NAME"

mkdir -p "$DIST_DIR"
rm -f "$ARCHIVE_PATH" "${ARCHIVE_PATH}.sha256"
ditto -c -k --sequesterRsrc --keepParent "$STAGE_DIR" "$ARCHIVE_PATH"
(cd "$DIST_DIR" && shasum -a 256 "$ARCHIVE_NAME" > "${ARCHIVE_NAME}.sha256")

echo "Packaged portable macOS archive:"
echo "  $ARCHIVE_PATH"
echo "  ${ARCHIVE_PATH}.sha256"
