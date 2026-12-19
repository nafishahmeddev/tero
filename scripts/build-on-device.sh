#!/usr/bin/env bash
# Build the bridge to the system's on-device model (macOS 26 and later,
# Apple silicon) into a folder. Needs Xcode 26 or later.
# Usage: scripts/build-on-device.sh <folder>
#   target/debug            for `cargo run` (the app looks beside itself)
#   Tero.app/…/Frameworks   for a bundle (scripts/bundle-macos.sh does it)
set -euo pipefail
out="${1:?usage: build-on-device.sh <folder>}"
cd "$(dirname "$0")/.."
mkdir -p "$out"
xcrun --sdk macosx swiftc -O -whole-module-optimization -parse-as-library \
  -target arm64-apple-macosx26.0 -module-name TeroOnDevice \
  -emit-library -o "$out/libtero_on_device.dylib" \
  -Xlinker -install_name -Xlinker @rpath/libtero_on_device.dylib \
  -Xlinker -dead_strip \
  -suppress-warnings \
  crates/tero-ai/shim/OnDevice.swift
strip -x "$out/libtero_on_device.dylib"
