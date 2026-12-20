#!/usr/bin/env bash
# Build Tero.app (and a zip of it) from a release binary.
# Usage: scripts/bundle-macos.sh [target-triple]   e.g. aarch64-apple-darwin
set -euo pipefail
cd "$(dirname "$0")/.."

target="${1:-}"
bin_dir="target/release"
if [[ -n "$target" ]]; then
  cargo build --release --locked -p tero --target "$target"
  bin_dir="target/$target/release"
else
  cargo build --release --locked -p tero
fi

version="$(cargo pkgid -p tero | sed 's/.*[#@]//')"
app="target/bundle/Tero.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin_dir/tero" "$app/Contents/MacOS/tero"
cp packaging/macos/Tero.icns "$app/Contents/Resources/Tero.icns"
sed "s/__VERSION__/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"

# The bridge to the system's on-device model: Apple silicon only, and only
# with an SDK that has the model (macOS 26). Without it the app works the
# same and Settings › AI says the model isn't available. A release must not
# lose it unnoticed: TERO_NEEDS_ON_DEVICE=1 makes its absence an error.
if lipo -archs "$app/Contents/MacOS/tero" | grep -qw arm64; then
  sdk="$(xcrun --sdk macosx --show-sdk-version)"
  if [ "${sdk%%.*}" -ge 26 ]; then
    scripts/build-on-device.sh "$app/Contents/Frameworks"
  elif [ "${TERO_NEEDS_ON_DEVICE:-}" = 1 ]; then
    echo "error: the on-device model bridge needs the macOS 26 SDK (found $sdk)" >&2
    exit 1
  else
    echo "note: macOS $sdk SDK; built without the on-device model bridge" >&2
  fi
fi

# The keychain trusts an app by its signature's designated requirement.
# Ad-hoc signing pins that to this build's hash, so every rebuild is a new
# app to the keychain and macOS asks for the login password again to read
# the safe key, even after "Always Allow". Signing with one lasting
# identity (TERO_SIGN_IDENTITY: a Developer ID, or a local code-signing
# certificate) keeps the requirement the same from build to build.
# Without TERO_SIGN_IDENTITY, the first lasting identity in the login
# keychain is used, never a revoked or expired one, and by its SHA-1 so two
# of the same name can't clash: a Developer ID, then an Apple Development
# certificate (free with an Apple ID in Xcode), then a local "Tero Local"
# one (see docs/releasing.md, "Signing").
if [ -z "${TERO_SIGN_IDENTITY:-}" ]; then
  found="$(security find-identity -v -p codesigning 2>/dev/null || true)"
  for kind in '"Developer ID Application: ' '"Apple Development: ' '"Tero Local"'; do
    TERO_SIGN_IDENTITY="$(printf '%s\n' "$found" | grep -F "$kind" | grep -v CSSMERR | head -1 | awk '{print $2}' || true)"
    if [ -n "$TERO_SIGN_IDENTITY" ]; then break; fi
  done
fi
if [ -n "${TERO_SIGN_IDENTITY:-}" ]; then
  # TERO_SIGN_HARDENED=1 (release builds with a Developer ID) adds the
  # hardened runtime and a secure timestamp, which notarisation requires.
  flags=()
  if [ "${TERO_SIGN_HARDENED:-}" = 1 ]; then flags=(--options runtime --timestamp); fi
  codesign --force --deep "${flags[@]+"${flags[@]}"}" --sign "$TERO_SIGN_IDENTITY" "$app"
else
  echo "note: TERO_SIGN_IDENTITY not set; signing ad hoc (the keychain will ask again after each rebuild)" >&2
  codesign --force --deep --sign - "$app"
fi

# TERO_BUNDLE_NAME names the zip (the release workflow sets it per CPU).
name="${TERO_BUNDLE_NAME:-Tero-$version-macos${target:+-$target}}"
(cd target/bundle && ditto -c -k --keepParent Tero.app "$name.zip")
echo "built $app"
