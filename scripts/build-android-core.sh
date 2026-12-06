#!/usr/bin/env bash
set -euo pipefail

# Builds liborcsync_core.so for Android (arm64-v8a) into orcsync-app's jniLibs.
# By default also builds the release Android APK; pass --core-only to stop after
# compiling the native library, and --rebuild to bypass mtime staleness checks.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
JNI_DIR="$ROOT_DIR/orcsync-app/android/app/src/main/jniLibs"
CORE_SO="$JNI_DIR/arm64-v8a/liborcsync_core.so"

CORE_ONLY=0
FORCE_REBUILD=0
for arg in "$@"; do
  case "$arg" in
    --core-only) CORE_ONLY=1 ;;
    --rebuild) FORCE_REBUILD=1 ;;
    -h|--help)
      echo "Usage: $0 [--core-only] [--rebuild]"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      echo "Usage: $0 [--core-only] [--rebuild]" >&2
      exit 1
      ;;
  esac
done

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-$ANDROID_HOME}"
if [ -z "${JAVA_HOME:-}" ] || [ ! -x "${JAVA_HOME}/bin/javac" ]; then
  if [ -x "$HOME/Android/jdk-21/bin/javac" ]; then
    export JAVA_HOME="$HOME/Android/jdk-21"
    export PATH="$JAVA_HOME/bin:$PATH"
  fi
fi
if [ -z "${ANDROID_NDK_HOME:-}" ] && [ -d "$ANDROID_HOME/ndk" ]; then
  LATEST_NDK="$(ls -1 "$ANDROID_HOME/ndk" | sort -V | tail -n 1)"
  if [ -n "$LATEST_NDK" ]; then
    export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$LATEST_NDK"
  fi
fi

needs_core_build=0
if [ "$FORCE_REBUILD" -eq 1 ] || [ ! -f "$CORE_SO" ]; then
  needs_core_build=1
elif find "$ROOT_DIR/orcsync-core/src" "$ROOT_DIR/orcsync-core/Cargo.toml" "$ROOT_DIR/orcsync-core/Cargo.lock" -newer "$CORE_SO" -print -quit | grep -q .; then
  needs_core_build=1
fi

if [ "$needs_core_build" -eq 1 ]; then
  if ! command -v cargo-ndk >/dev/null 2>&1; then
    echo "Error: cargo-ndk is not installed. Run: cargo install cargo-ndk" >&2
    exit 1
  fi

  if ! rustup target list --installed | grep -q '^aarch64-linux-android$'; then
    echo "Installing missing Rust target aarch64-linux-android..."
    rustup target add aarch64-linux-android
  fi

  if [ -z "${ANDROID_NDK_HOME:-}" ] || [ ! -d "$ANDROID_NDK_HOME" ]; then
    echo "Error: ANDROID_NDK_HOME not found under $ANDROID_HOME/ndk" >&2
    exit 1
  fi

  mkdir -p "$JNI_DIR"

  echo "Using ANDROID_HOME=$ANDROID_HOME"
  echo "Using ANDROID_NDK_HOME=$ANDROID_NDK_HOME"
  echo "Building liborcsync_core.so for Android (arm64-v8a)..."
  (cd "$ROOT_DIR/orcsync-core" && cargo ndk -t arm64-v8a -o "$JNI_DIR" build --release --lib)
else
  echo "liborcsync_core.so is up to date ($CORE_SO). Pass --rebuild to force."
fi

if [ "$CORE_ONLY" -eq 1 ]; then
  exit 0
fi

echo "Building ORCSync Android APK (arm64-v8a)..."
(cd "$ROOT_DIR/orcsync-app" && flutter build apk --release --target-platform android-arm64)

APP_VERSION_RAW="$(grep -E '^version:' "$ROOT_DIR/orcsync-app/pubspec.yaml" | head -n 1 | sed -E 's/^version:[[:space:]]*([^ #]+).*/\1/')"
VERSION="${APP_VERSION_RAW%%+*}"
if [ -z "$VERSION" ]; then
  VERSION="0.0.0"
fi

SRC_APK="$ROOT_DIR/orcsync-app/build/app/outputs/flutter-apk/app-release.apk"
ANDROID_DIST_DIR="$ROOT_DIR/dist/android"
DIST_APK="$ANDROID_DIST_DIR/ORCSync-${VERSION}.apk"
mkdir -p "$ANDROID_DIST_DIR"
cp -f "$SRC_APK" "$DIST_APK"
(cd "$ANDROID_DIST_DIR" && sha256sum "ORCSync-${VERSION}.apk" > "ORCSync-${VERSION}.apk.sha256")

echo "Done! APK is at: $SRC_APK"
echo "Packaged Android APK:"
echo "  $DIST_APK"
echo "  ${DIST_APK}.sha256"
