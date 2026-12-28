#!/usr/bin/env bash
# scripts/make-dmg.sh
#
# Package dist/rust/TunnelWing.app as dist/rust/TunnelWing-<version>.dmg for distribution.
#
# Packaging notes:
# - The script uses hdiutil and ditto, which ship with macOS.
#   A fresh clone can build a DMG without installing create-dmg,
#   and recipients can open the image with the system tools.
# - Only --notarize uploads the signed image to Apple.
# - The image contains TunnelWing.app and an Applications symlink.
#   Drag the app to Applications to install it.
#
# Usage:
#   scripts/make-dmg.sh              # Run make-app.sh, then build the image
#   scripts/make-dmg.sh --signed     # Sign the app and DMG in dist/signed
#   scripts/make-dmg.sh --notarize   # Sign, submit, staple, and verify the DMG
#   scripts/make-dmg.sh --no-build   # Package the existing dist/rust/TunnelWing.app
#   scripts/make-dmg.sh --open       # Open the finished image
#
# Environment:
#   APP_VERSION   Version (default: read from dist/rust/TunnelWing.app/Contents/Info.plist)
#   DMG_NAME      Volume name (default: "TunnelWing Installer")
#   CODESIGN_ID   Full Developer ID Application name or SHA-1 fingerprint
#   NOTARY_PROFILE  notarytool keychain profile (default: TunnelWing)

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# --- Constants ---
APP_NAME="TunnelWing"
DIST_DIR="dist/rust"
DMG_VOLNAME="${DMG_NAME:-TunnelWing Installer}"

# --- Arguments ---
DO_BUILD=1
DO_OPEN=0
SIGNED=0
NOTARIZE=0
for arg in "$@"; do
  case "$arg" in
    --signed)   SIGNED=1 ;;
    --notarize) SIGNED=1; NOTARIZE=1 ;;
    --no-build) DO_BUILD=0 ;;
    --open)     DO_OPEN=1 ;;
    -h|--help)  sed -n '2,26p' "$0"; exit 0 ;;
    *) echo "❌ Unknown argument: $arg" >&2; exit 2 ;;
  esac
done

# --- 1. Ensure the app bundle exists ---
if [[ "$SIGNED" == 1 ]]; then
  source scripts/developer-id.sh
  DIST_DIR="dist/signed"
  ./scripts/make-app.sh --signed
elif [[ "$DO_BUILD" == 1 ]]; then
  ./scripts/make-app.sh
fi

APP_PATH="$DIST_DIR/$APP_NAME.app"
if [[ ! -d "$APP_PATH" ]]; then
  echo "❌ Cannot find $APP_PATH. Run make-app.sh first." >&2
  exit 1
fi

# --- 2. Read the version ---
if [[ -z "${APP_VERSION:-}" ]]; then
  APP_VERSION="$(/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" \
    "${APP_PATH}/Contents/Info.plist" 2>/dev/null || echo "0.0.0-dev")"
fi
DMG_FINAL="${DIST_DIR}/${APP_NAME}-${APP_VERSION}.dmg"

echo "▶ DMG packager"
echo "   app path      : $APP_PATH"
echo "   version       : $APP_VERSION"
echo "   volume name   : $DMG_VOLNAME"
echo "   output        : $DMG_FINAL"
echo

# Assemble and verify in a temporary directory before replacing the artifact.
STAGE_DIR="$(mktemp -d -t tunnelwing-dmg)"
trap 'rm -rf "$STAGE_DIR"' EXIT
mkdir "$STAGE_DIR/content"
ditto "$APP_PATH" "$STAGE_DIR/content/$APP_NAME.app"
ln -s /Applications "$STAGE_DIR/content/Applications"
hdiutil create -srcfolder "$STAGE_DIR/content" -volname "$DMG_VOLNAME" \
    -fs HFS+ -format UDZO "$STAGE_DIR/package.dmg"
if [[ "$SIGNED" == 1 ]]; then
  bundle_id="$(plutil -extract CFBundleIdentifier raw "$APP_PATH/Contents/Info.plist")"
  codesign --sign "$CODESIGN_ID" --timestamp --identifier "$bundle_id.dmg" "$STAGE_DIR/package.dmg"
  verify_developer_id "$STAGE_DIR/package.dmg"
fi
hdiutil verify "$STAGE_DIR/package.dmg"
mv "$STAGE_DIR/package.dmg" "$DMG_FINAL"

if [[ "$NOTARIZE" == 1 ]]; then
  ./scripts/notarize.sh "$DMG_FINAL"
  DMG_FINAL="dist/notarized/${DMG_FINAL##*/}"
fi

DMG_SIZE="$(du -h "$DMG_FINAL" | awk '{print $1}')"
echo
echo "✅ Packaged $DMG_FINAL ($DMG_SIZE)"
echo
echo "Installation instructions to include with the DMG:"
echo "────────────────────────────────────────────────────"
echo "1. Double-click TunnelWing-${APP_VERSION}.dmg to mount it."
echo "2. Drag TunnelWing to Applications."
echo "3. Requires an Apple Silicon Mac with macOS 14 Sonoma or later."
if [[ "$NOTARIZE" == 0 ]]; then
  echo "This image has not been notarized. Use make notarize before distribution."
fi
echo "────────────────────────────────────────────────────"

if [[ "$DO_OPEN" == "1" ]]; then
  echo
  echo "▶ open $DMG_FINAL"
  open "$DMG_FINAL"
fi
