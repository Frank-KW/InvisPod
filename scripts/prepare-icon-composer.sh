#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  exit 0
fi

invispod_script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
invispod_repo_dir="$(cd "${invispod_script_dir}/.." && pwd)"
invispod_icon_root="${invispod_repo_dir}/src-tauri/icons"
invispod_icon_manifest="${invispod_icon_root}/generated/source.sha256"

[[ -f "${invispod_icon_root}/icon.png" ]] || {
  echo "Missing generated 1024px InvisPod icon." >&2
  exit 1
}
[[ -f "${invispod_icon_root}/icon.icns" ]] || {
  echo "Missing generated InvisPod ICNS." >&2
  exit 1
}

invispod_current_hashes="$(
  cd "${invispod_repo_dir}"
  shasum -a 256 \
    src-tauri/icons/AppIcon.icon/icon.json \
    src-tauri/icons/AppIcon.icon/Assets/mark.png \
    src-tauri/icons/icon-source/invispod-master.png \
    src-tauri/icons/icon.png \
    src-tauri/icons/icon.icns
)"
invispod_expected_hashes="$(cat "${invispod_icon_manifest}")"
if [[ "${invispod_current_hashes}" != "${invispod_expected_hashes}" ]]; then
  echo "Icon Composer source changed without refreshing generated assets and source.sha256." >&2
  exit 1
fi

# The checked-in Icon Composer source remains ready for adaptive macOS exports.
# Automated builds use the matching ICNS until the local Icon Composer license
# has been accepted and a new Assets.car can be reviewed and checked in.
