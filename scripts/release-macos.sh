#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

export RUSTUP_HOME="${RUSTUP_HOME:-$ROOT_DIR/.rustup}"
export CARGO_HOME="${CARGO_HOME:-$ROOT_DIR/.cargo}"
export PATH="$CARGO_HOME/bin:$PATH"

if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo is not available. Install Rust first, or source \"$CARGO_HOME/env\"."
  exit 1
fi

TARGET_ARG=""
TARGET_TRIPLE=""
PASS_THROUGH_ARGS=()
SKIP_SIGNING=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target)
      TARGET_ARG="$1"
      TARGET_TRIPLE="${2:-}"
      PASS_THROUGH_ARGS+=("$1")
      if [[ -n "$TARGET_TRIPLE" ]]; then
        PASS_THROUGH_ARGS+=("$TARGET_TRIPLE")
        shift 2
      else
        echo "--target requires a target triple."
        exit 1
      fi
      ;;
    *)
      if [[ "$1" == "--no-sign" ]]; then
        SKIP_SIGNING=1
      fi
      PASS_THROUGH_ARGS+=("$1")
      shift
      ;;
  esac
done

if [[ -n "$TARGET_TRIPLE" ]]; then
  BUILD_ROOT="$ROOT_DIR/src-tauri/target/$TARGET_TRIPLE/release"
else
  BUILD_ROOT="$ROOT_DIR/src-tauri/target/release"
fi

if command -v jq >/dev/null 2>&1; then
  PRODUCT_NAME="$(jq -r '.productName' "$ROOT_DIR/src-tauri/tauri.conf.json")"
else
  PRODUCT_NAME="$(node -p "JSON.parse(require('fs').readFileSync(process.argv[1],'utf8')).productName" "$ROOT_DIR/src-tauri/tauri.conf.json")"
fi
APP_PATH="$BUILD_ROOT/bundle/macos/$PRODUCT_NAME.app"
DAMAGE_ROOT="$BUILD_ROOT/bundle/dmg"

if [[ -n "$TARGET_TRIPLE" ]]; then
  DMG_ARCH="${TARGET_TRIPLE%%-*}"
  if [[ "$TARGET_TRIPLE" == "universal-apple-darwin" ]]; then
    DMG_ARCH="universal"
  fi
else
  DMG_ARCH="$(uname -m)"
fi

if command -v jq >/dev/null 2>&1; then
  APP_VERSION="$(jq -r '.version' "$ROOT_DIR/package.json")"
else
  APP_VERSION="$(node -p "JSON.parse(require('fs').readFileSync(process.argv[1],'utf8')).version" "$ROOT_DIR/package.json")"
fi
DMG_NAME="${PRODUCT_NAME}_${APP_VERSION}_${DMG_ARCH}.dmg"
DMG_PATH="$DAMAGE_ROOT/$DMG_NAME"

cd "$ROOT_DIR"
npm run tauri -- build --bundles app "${PASS_THROUGH_ARGS[@]}"

mkdir -p "$DAMAGE_ROOT"

STAGING_DIR="$(mktemp -d "$DAMAGE_ROOT/staging.XXXXXX")"
cleanup() {
  rm -rf "$STAGING_DIR"
}
trap cleanup EXIT

cp -R "$APP_PATH" "$STAGING_DIR/"
ln -s /Applications "$STAGING_DIR/Applications"
rm -f "$DMG_PATH"

hdiutil create \
  -volname "$PRODUCT_NAME" \
  -srcfolder "$STAGING_DIR" \
  -ov \
  -format UDZO \
  "$DMG_PATH" >/dev/null

if [[ "$SKIP_SIGNING" -eq 0 ]]; then
  if [[ -n "${APPLE_API_ISSUER:-}" && -n "${APPLE_API_KEY:-}" && -n "${APPLE_API_KEY_PATH:-}" ]]; then
    echo "Submitting DMG for notarization with App Store Connect API credentials..."
    xcrun notarytool submit \
      "$DMG_PATH" \
      --key "$APPLE_API_KEY_PATH" \
      --key-id "$APPLE_API_KEY" \
      --issuer "$APPLE_API_ISSUER" \
      --wait
    xcrun stapler staple "$DMG_PATH"
  elif [[ -n "${APPLE_ID:-}" && -n "${APPLE_PASSWORD:-}" && -n "${APPLE_TEAM_ID:-}" ]]; then
    echo "Submitting DMG for notarization with Apple ID credentials..."
    xcrun notarytool submit \
      "$DMG_PATH" \
      --apple-id "$APPLE_ID" \
      --password "$APPLE_PASSWORD" \
      --team-id "$APPLE_TEAM_ID" \
      --wait
    xcrun stapler staple "$DMG_PATH"
  fi
fi

echo "Created app bundle: $APP_PATH"
echo "Created dmg: $DMG_PATH"
