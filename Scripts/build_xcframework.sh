#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PKG_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
BRIDGE_DIR="$PKG_DIR/NativeBridge"
INCLUDE_DIR="$BRIDGE_DIR/include"
OUT_DIR="${1:-$PKG_DIR/Binaries}"
BUILD_DIR="$PKG_DIR/.build/deepfilternet"
XCFRAMEWORK_NAME="deepfilternet.xcframework"
ZIP_NAME="deepfilternet.xcframework.zip"

TARGETS=(
  "aarch64-apple-darwin"
  "aarch64-apple-ios"
  "aarch64-apple-ios-sim"
)

MACOS_MIN_VERSION="${MACOS_MIN_VERSION:-14.0}"
IOS_MIN_VERSION="${IOS_MIN_VERSION:-16.4}"

mkdir -p "$BUILD_DIR" "$OUT_DIR"

for target in "${TARGETS[@]}"; do
  echo "==> ensuring Rust target: $target"
  rustup target add "$target"
done

for target in "${TARGETS[@]}"; do
  case "$target" in
    aarch64-apple-darwin)
      echo "==> building Rust staticlib: $target (macOS min $MACOS_MIN_VERSION)"
      env MACOSX_DEPLOYMENT_TARGET="$MACOS_MIN_VERSION" \
        cargo build \
          --manifest-path "$BRIDGE_DIR/Cargo.toml" \
          --release \
          --target "$target"
      ;;
    aarch64-apple-ios)
      echo "==> building Rust staticlib: $target (iOS min $IOS_MIN_VERSION)"
      env IPHONEOS_DEPLOYMENT_TARGET="$IOS_MIN_VERSION" \
        cargo build \
          --manifest-path "$BRIDGE_DIR/Cargo.toml" \
          --release \
          --target "$target"
      ;;
    aarch64-apple-ios-sim)
      echo "==> building Rust staticlib: $target (iOS Simulator min $IOS_MIN_VERSION)"
      env IPHONEOS_DEPLOYMENT_TARGET="$IOS_MIN_VERSION" \
        cargo build \
          --manifest-path "$BRIDGE_DIR/Cargo.toml" \
          --release \
          --target "$target"
      ;;
    *)
      echo "unsupported target: $target"
      exit 1
      ;;
  esac
done

MACOS_LIB="$BRIDGE_DIR/target/aarch64-apple-darwin/release/libdeepfilternet_bridge.a"
IOS_LIB="$BRIDGE_DIR/target/aarch64-apple-ios/release/libdeepfilternet_bridge.a"
IOSSIM_LIB="$BRIDGE_DIR/target/aarch64-apple-ios-sim/release/libdeepfilternet_bridge.a"

if [[ ! -f "$MACOS_LIB" || ! -f "$IOS_LIB" || ! -f "$IOSSIM_LIB" ]]; then
  echo "missing one or more static libraries"
  exit 1
fi

rm -rf "$BUILD_DIR/$XCFRAMEWORK_NAME" "$BUILD_DIR/$ZIP_NAME"

echo "==> creating xcframework"
xcodebuild -create-xcframework \
  -library "$MACOS_LIB" -headers "$INCLUDE_DIR" \
  -library "$IOS_LIB" -headers "$INCLUDE_DIR" \
  -library "$IOSSIM_LIB" -headers "$INCLUDE_DIR" \
  -output "$BUILD_DIR/$XCFRAMEWORK_NAME"

echo "==> zipping xcframework"
(
  cd "$BUILD_DIR"
  ditto -c -k --sequesterRsrc --keepParent "$XCFRAMEWORK_NAME" "$ZIP_NAME"
)

cp -f "$BUILD_DIR/$ZIP_NAME" "$OUT_DIR/$ZIP_NAME"

CHECKSUM="$(swift package compute-checksum "$OUT_DIR/$ZIP_NAME")"
echo
echo "artifact: $OUT_DIR/$ZIP_NAME"
echo "checksum: $CHECKSUM"
