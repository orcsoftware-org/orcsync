#!/usr/bin/env bash
set -euo pipefail

# Builds liborcsync_core.so for Android (arm64-v8a) into orcsync-app's jniLibs,
# verifies 16 KB ELF LOAD segment alignment (required for Android 15+ / Google Play),
# and packages release APK and/or Play Store App Bundle (.aab) into dist/android/.
#
# Usage:
#   ./scripts/build-android-core.sh [--core-only | --aab | --all] [--rebuild]

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
JNI_DIR="$ROOT_DIR/orcsync-app/android/app/src/main/jniLibs"
CORE_SO="$JNI_DIR/arm64-v8a/liborcsync_core.so"

CORE_ONLY=0
BUILD_APK=1
BUILD_AAB=0
FORCE_REBUILD=0
for arg in "$@"; do
  case "$arg" in
    --core-only)
      CORE_ONLY=1
      BUILD_APK=0
      BUILD_AAB=0
      ;;
    --aab)
      CORE_ONLY=0
      BUILD_APK=0
      BUILD_AAB=1
      ;;
    --all)
      CORE_ONLY=0
      BUILD_APK=1
      BUILD_AAB=1
      ;;
    --rebuild) FORCE_REBUILD=1 ;;
    -h|--help)
      echo "Usage: $0 [--core-only | --aab | --all] [--rebuild]"
      echo "  (default)    Build liborcsync_core.so (if stale) and release APK"
      echo "  --core-only  Build liborcsync_core.so only"
      echo "  --aab        Build liborcsync_core.so and Play Store release AAB (requires release keystore)"
      echo "  --all        Build liborcsync_core.so, release APK, and Play Store release AAB"
      echo "  --rebuild    Bypass mtime staleness check for liborcsync_core.so"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      echo "Usage: $0 [--core-only | --aab | --all] [--rebuild]" >&2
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

verify_16kb_alignment() {
  local so_path="$1"
  local readelf_bin=""
  if [ -n "${ANDROID_NDK_HOME:-}" ]; then
    readelf_bin="$(find "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt" -name llvm-readelf -type f 2>/dev/null | head -n 1 || true)"
  fi
  if [ -z "$readelf_bin" ] && command -v readelf >/dev/null 2>&1; then
    readelf_bin="$(command -v readelf)"
  fi
  if [ -z "$readelf_bin" ]; then
    echo "Warning: neither llvm-readelf nor readelf found; skipping 16 KB ELF alignment check." >&2
    return 0
  fi

  local bad_align=0
  while IFS= read -r line; do
    # Extract trailing alignment column (e.g. 0x4000 or 0x10000)
    local align_hex
    align_hex="$(echo "$line" | awk '{print $NF}')"
    if [[ "$align_hex" =~ ^0x[0-9a-fA-F]+$ ]]; then
      local align_dec=$((align_hex))
      if [ "$align_dec" -lt 16384 ]; then
        echo "Error: $so_path has PT_LOAD alignment $align_hex (< 16 KB / 0x4000): $line" >&2
        bad_align=1
      fi
    fi
  done < <("$readelf_bin" -lW "$so_path" | grep -E '^[[:space:]]*LOAD[[:space:]]')

  if [ "$bad_align" -ne 0 ]; then
    echo "Android 15+ / Google Play requires 16 KB ELF page alignment for arm64-v8a native libraries." >&2
    exit 1
  fi
  echo "Verified 16 KB ELF PT_LOAD alignment for $so_path"
}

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
  (
    cd "$ROOT_DIR/orcsync-core"
    RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C link-arg=-Wl,-z,max-page-size=16384" \
      cargo ndk -t arm64-v8a -o "$JNI_DIR" build --release --lib
  )
else
  echo "liborcsync_core.so is up to date ($CORE_SO). Pass --rebuild to force."
fi

verify_16kb_alignment "$CORE_SO"

if [ "$CORE_ONLY" -eq 1 ]; then
  exit 0
fi

APP_VERSION_RAW="$(grep -E '^version:' "$ROOT_DIR/orcsync-app/pubspec.yaml" | head -n 1 | sed -E 's/^version:[[:space:]]*([^ #]+).*/\1/')"
VERSION="${APP_VERSION_RAW%%+*}"
if [ -z "$VERSION" ]; then
  VERSION="0.0.0"
fi

ANDROID_DIST_DIR="$ROOT_DIR/dist/android"
mkdir -p "$ANDROID_DIST_DIR"

if [ "$BUILD_APK" -eq 1 ]; then
  echo "Building ORCSync Android APK (arm64-v8a)..."
  (cd "$ROOT_DIR/orcsync-app" && flutter build apk --release --target-platform android-arm64)

  SRC_APK="$ROOT_DIR/orcsync-app/build/app/outputs/flutter-apk/app-release.apk"
  DIST_APK="$ANDROID_DIST_DIR/ORCSync-${VERSION}.apk"
  cp -f "$SRC_APK" "$DIST_APK"
  (cd "$ANDROID_DIST_DIR" && sha256sum "ORCSync-${VERSION}.apk" > "ORCSync-${VERSION}.apk.sha256")

  echo "Packaged Android APK:"
  echo "  $DIST_APK"
  echo "  ${DIST_APK}.sha256"
fi

if [ "$BUILD_AAB" -eq 1 ]; then
  echo "Building ORCSync Play Store Android App Bundle (.aab)..."
  (cd "$ROOT_DIR/orcsync-app" && flutter build appbundle --release)

  SRC_AAB="$ROOT_DIR/orcsync-app/build/app/outputs/bundle/release/app-release.aab"
  DIST_AAB="$ANDROID_DIST_DIR/ORCSync-${VERSION}.aab"
  cp -f "$SRC_AAB" "$DIST_AAB"
  (cd "$ANDROID_DIST_DIR" && sha256sum "ORCSync-${VERSION}.aab" > "ORCSync-${VERSION}.aab.sha256")

  SRC_MAPPING="$ROOT_DIR/orcsync-app/build/app/outputs/mapping/release/mapping.txt"
  if [ -f "$SRC_MAPPING" ]; then
    DIST_MAPPING="$ANDROID_DIST_DIR/ORCSync-${VERSION}-mapping.txt"
    cp -f "$SRC_MAPPING" "$DIST_MAPPING"
    echo "Copied R8 mapping file:"
    echo "  $DIST_MAPPING"
  fi

  echo "Packaged Play Store Android App Bundle:"
  echo "  $DIST_AAB"
  echo "  ${DIST_AAB}.sha256"
fi
