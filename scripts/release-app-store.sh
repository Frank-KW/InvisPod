#!/usr/bin/env bash
set -euo pipefail

invispod_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
invispod_target="universal-apple-darwin"
invispod_smoke=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target)
      invispod_target="${2:-}"
      [[ -n "${invispod_target}" ]] || { echo "--target requires a Rust target triple." >&2; exit 1; }
      shift 2
      ;;
    --smoke)
      invispod_smoke=1
      shift
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

export RUSTUP_HOME="${RUSTUP_HOME:-${invispod_root}/.rustup}"
export CARGO_HOME="${CARGO_HOME:-${invispod_root}/.cargo}"
export CARGO_TARGET_DIR="${invispod_root}/src-tauri/target/app-store"
export PATH="${CARGO_HOME}/bin:${PATH}"

invispod_config="${invispod_root}/src-tauri/tauri.app-store.conf.json"
invispod_entitlements="${invispod_root}/src-tauri/mac-app-store/InvisPod.entitlements"
invispod_bundle_id="com.cambtic.invispod"
invispod_team_id="7V3G5CLZS8"
invispod_app="${CARGO_TARGET_DIR}/${invispod_target}/release/bundle/macos/InvisPod.app"
invispod_output_dir="${invispod_root}/release-artifacts/app-store"
invispod_version="$(node -p "JSON.parse(require('fs').readFileSync(process.argv[1],'utf8')).version" "${invispod_root}/package.json")"
invispod_pkg="${invispod_output_dir}/InvisPod_${invispod_version}_app-store.pkg"

plutil -lint "${invispod_entitlements}" >/dev/null

if [[ "${invispod_smoke}" -eq 1 ]]; then
  cd "${invispod_root}"
  npm run tauri -- build --bundles app --target "${invispod_target}" --config "${invispod_config}" --no-sign
  bash "${invispod_root}/scripts/verify-macos-bundle.sh" "${invispod_app}" --app-store-smoke
  echo "Created unsigned App Store smoke bundle: ${invispod_app}"
  exit 0
fi

invispod_profile="${APP_STORE_PROVISIONING_PROFILE:-}"
invispod_app_identity="${APP_STORE_APP_SIGNING_IDENTITY:-}"
invispod_installer_identity="${APP_STORE_INSTALLER_SIGNING_IDENTITY:-}"

[[ -f "${invispod_profile}" ]] || {
  echo "Set APP_STORE_PROVISIONING_PROFILE to the CambTIC Mac App Store Connect provisioning profile." >&2
  exit 1
}
[[ -n "${invispod_app_identity}" ]] || {
  echo "Set APP_STORE_APP_SIGNING_IDENTITY to CambTIC's Apple Distribution or Mac App Distribution identity." >&2
  exit 1
}
[[ -n "${invispod_installer_identity}" ]] || {
  echo "Set APP_STORE_INSTALLER_SIGNING_IDENTITY to CambTIC's Mac Installer Distribution identity." >&2
  exit 1
}

invispod_profile_plist="$(mktemp)"
cleanup() {
  rm -f "${invispod_profile_plist}"
}
trap cleanup EXIT

security cms -D -i "${invispod_profile}" > "${invispod_profile_plist}"
invispod_profile_app_id="$(plutil -extract Entitlements.com.apple.application-identifier raw -o - "${invispod_profile_plist}")"
[[ "${invispod_profile_app_id}" == "${invispod_team_id}.${invispod_bundle_id}" ]] || {
  echo "Provisioning profile is for ${invispod_profile_app_id}, expected ${invispod_team_id}.${invispod_bundle_id}." >&2
  exit 1
}

security find-identity -v -p codesigning | grep -Fq "${invispod_app_identity}" || {
  echo "App signing identity is not available in the current keychain: ${invispod_app_identity}" >&2
  exit 1
}

cd "${invispod_root}"
npm run tauri -- build --bundles app --target "${invispod_target}" --config "${invispod_config}" --no-sign
cp "${invispod_profile}" "${invispod_app}/Contents/embedded.provisionprofile"

codesign --force --deep --options runtime --timestamp \
  --entitlements "${invispod_entitlements}" \
  --sign "${invispod_app_identity}" \
  "${invispod_app}"

bash "${invispod_root}/scripts/verify-macos-bundle.sh" "${invispod_app}" --require-app-store-signature

mkdir -p "${invispod_output_dir}"
rm -f "${invispod_pkg}"
xcrun productbuild \
  --sign "${invispod_installer_identity}" \
  --component "${invispod_app}" /Applications \
  "${invispod_pkg}"

pkgutil --check-signature "${invispod_pkg}"
echo "Created Mac App Store package: ${invispod_pkg}"
