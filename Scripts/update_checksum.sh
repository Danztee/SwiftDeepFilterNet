#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "usage: $0 /absolute/path/to/deepfilternet.xcframework.zip"
  exit 1
fi

ZIP_PATH="$1"
PKG_FILE="$(cd "$(dirname "$0")/.." && pwd)/Package.swift"

if [[ ! -f "$ZIP_PATH" ]]; then
  echo "zip not found: $ZIP_PATH"
  exit 1
fi

CHECKSUM="$(swift package compute-checksum "$ZIP_PATH")"
echo "computed checksum: $CHECKSUM"

if [[ "$(uname)" == "Darwin" ]]; then
  sed -i '' "s|checksum: \".*\"|checksum: \"$CHECKSUM\"|g" "$PKG_FILE"
else
  sed -i "s|checksum: \".*\"|checksum: \"$CHECKSUM\"|g" "$PKG_FILE"
fi

echo "updated: $PKG_FILE"
