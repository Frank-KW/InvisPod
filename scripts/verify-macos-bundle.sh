#!/usr/bin/env bash
set -euo pipefail

invispod_script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
invispod_repo_dir="$(cd "${invispod_script_dir}/.." && pwd)"
invispod_bundle="${1:-${invispod_repo_dir}/src-tauri/target/debug/bundle/macos/InvisPod.app}"
invispod_mode="${2:---allow-unsigned}"
invispod_plist="${invispod_bundle}/Contents/Info.plist"
invispod_resources="${invispod_bundle}/Contents/Resources"

[[ -d "${invispod_bundle}" ]] || { echo "App bundle not found: ${invispod_bundle}" >&2; exit 1; }
[[ -f "${invispod_resources}/AppIcon.icns" ]] || { echo "AppIcon.icns is missing." >&2; exit 1; }

[[ "$(plutil -extract CFBundleIconFile raw -o - "${invispod_plist}")" == "AppIcon" ]] || {
  echo "CFBundleIconFile must be AppIcon." >&2
  exit 1
}
[[ "$(plutil -extract LSMinimumSystemVersion raw -o - "${invispod_plist}")" == "14.0" ]] || {
  echo "LSMinimumSystemVersion must be 14.0." >&2
  exit 1
}

if codesign --verify --deep --strict "${invispod_bundle}" >/dev/null 2>&1; then
  echo "Bundle signature is structurally valid."
elif [[ "${invispod_mode}" == "--require-release-signature" ]]; then
  echo "A valid bundle signature is required for release verification." >&2
  exit 1
else
  echo "Bundle is unsigned, as expected for a local smoke build."
fi

if [[ "${invispod_mode}" == "--app-store-smoke" ]]; then
  [[ "$(plutil -extract CFBundleIdentifier raw -o - "${invispod_plist}")" == "com.cambtic.invispod" ]] || {
    echo "App Store smoke bundle has the wrong bundle identifier." >&2
    exit 1
  }
  [[ "$(plutil -extract ITSAppUsesNonExemptEncryption raw -o - "${invispod_plist}")" == "true" ]] || {
    echo "App Store encryption declaration is missing." >&2
    exit 1
  }
  plutil -lint "${invispod_repo_dir}/src-tauri/mac-app-store/InvisPod.entitlements" >/dev/null
fi

if [[ "${invispod_mode}" == "--require-release-signature" ]]; then
  invispod_signature="$(codesign -dv --verbose=4 "${invispod_bundle}" 2>&1)"
  grep -q '^Authority=Developer ID Application:' <<<"${invispod_signature}" || {
    echo "Release bundle is not signed by a Developer ID Application identity." >&2
    exit 1
  }
  spctl --assess --type execute --verbose=4 "${invispod_bundle}"
  xcrun stapler validate "${invispod_bundle}"
fi

if [[ "${invispod_mode}" == "--require-app-store-signature" ]]; then
  invispod_signature="$(codesign -dv --verbose=4 "${invispod_bundle}" 2>&1)"
  grep -Eq '^Authority=(Apple Distribution|Mac App Distribution):' <<<"${invispod_signature}" || {
    echo "App Store bundle is not signed by an Apple Distribution identity." >&2
    exit 1
  }
  [[ -f "${invispod_bundle}/Contents/embedded.provisionprofile" ]] || {
    echo "App Store provisioning profile is missing from the bundle." >&2
    exit 1
  }
  invispod_entitlements="$(codesign -d --entitlements :- "${invispod_bundle}" 2>/dev/null)"
  grep -q '<key>com.apple.security.app-sandbox</key>' <<<"${invispod_entitlements}" || {
    echo "App Store sandbox entitlement is missing." >&2
    exit 1
  }
  grep -q '<key>com.apple.security.files.user-selected.read-write</key>' <<<"${invispod_entitlements}" || {
    echo "User-selected file entitlement is missing." >&2
    exit 1
  }
fi

echo "InvisPod macOS bundle verification passed: ${invispod_bundle}"
