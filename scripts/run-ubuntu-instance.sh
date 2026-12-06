#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DAEMON_BIN="$ROOT_DIR/orcsync-core/target/release/orcsync-daemon"
APP_BUNDLE="$ROOT_DIR/orcsync-app/build/linux/x64/release/bundle/orcsync_app"

FORCE_REBUILD=0
if [ "${1:-}" = "--rebuild" ]; then
  FORCE_REBUILD=1
  shift
fi

needs_daemon_build=0
if [ "$FORCE_REBUILD" -eq 1 ] || [ ! -x "$DAEMON_BIN" ]; then
  needs_daemon_build=1
elif find "$ROOT_DIR/orcsync-core/src" "$ROOT_DIR/orcsync-core/Cargo.toml" -newer "$DAEMON_BIN" -print -quit | grep -q .; then
  needs_daemon_build=1
fi

if [ "$needs_daemon_build" -eq 1 ]; then
  echo "Building orcsync-daemon (release)..."
  (cd "$ROOT_DIR/orcsync-core" && cargo build --release --bin orcsync-daemon)
fi

needs_app_build=0
if [ "$FORCE_REBUILD" -eq 1 ] || [ ! -x "$APP_BUNDLE" ]; then
  needs_app_build=1
elif find "$ROOT_DIR/orcsync-app/lib" "$ROOT_DIR/orcsync-app/linux" "$ROOT_DIR/orcsync-app/assets" "$ROOT_DIR/orcsync-app/pubspec.yaml" -newer "$APP_BUNDLE" -print -quit | grep -q .; then
  needs_app_build=1
fi

if [ "$needs_app_build" -eq 1 ]; then
  echo "Building ORCSync App (Linux release)..."
  (cd "$ROOT_DIR/orcsync-app" && flutter build linux --release)
fi

# Install desktop icon and .desktop launcher into ~/.local/share so Ubuntu/GNOME
# dock and window switcher display the Orcsync icon for com.orcsync.orcsync_app.
ICON_PNG="$ROOT_DIR/orcsync-app/linux/runner/orcsync_icon.png"
ICON_SVG="$ROOT_DIR/orcsync-app/linux/runner/orcsync_icon.svg"
LOCAL_APPS_DIR="$HOME/.local/share/applications"
LOCAL_ICON_256_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
LOCAL_ICON_SVG_DIR="$HOME/.local/share/icons/hicolor/scalable/apps"

if [ -f "$ICON_PNG" ]; then
  mkdir -p "$LOCAL_APPS_DIR" "$LOCAL_ICON_256_DIR" "$LOCAL_ICON_SVG_DIR"
  cp -f "$ICON_PNG" "$LOCAL_ICON_256_DIR/com.orcsync.orcsync_app.png"
  if [ -f "$ICON_SVG" ]; then
    cp -f "$ICON_SVG" "$LOCAL_ICON_SVG_DIR/com.orcsync.orcsync_app.svg"
  fi
  cat > "$LOCAL_APPS_DIR/com.orcsync.orcsync_app.desktop" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=ORCSync
Comment=Direct LAN Peer-to-Peer File Sync
Exec=$ROOT_DIR/scripts/run-ubuntu-instance.sh
Icon=$LOCAL_ICON_256_DIR/com.orcsync.orcsync_app.png
Terminal=false
Categories=Utility;FileTools;Network;
StartupWMClass=com.orcsync.orcsync_app
EOF
fi

export ORCSYNC_DAEMON_BIN="$DAEMON_BIN"
export GDK_BACKEND="${GDK_BACKEND:-x11}"

if [ $# -ge 1 ]; then
  INSTANCE_ID="$1"
  DISPLAY_NAME="${2:-ORCSync ($INSTANCE_ID)}"
  DATA_DIR="${3:-$HOME/.local/share/orcsync-instances/$INSTANCE_ID}"
  export ORCSYNC_ARCHIVE_DIR="${ORCSYNC_ARCHIVE_DIR:-$DATA_DIR/ORCSync}"
  echo "Starting ORCSync App for instance '$INSTANCE_ID' ($DISPLAY_NAME) -> $DATA_DIR"
  exec "$APP_BUNDLE" --display-name "$DISPLAY_NAME" --data-dir "$DATA_DIR"
else
  echo "Starting ORCSync App..."
  exec "$APP_BUNDLE"
fi
