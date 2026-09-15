# InvisPod security and platform support policy

Effective 13 September 2026, InvisPod supports **macOS 14 Sonoma and later**.

## Why macOS 14 is the floor

InvisPod uses the operating system's WebKit through Tauri and Wry. Shipping a newer InvisPod binary does not patch an old system WebKit. macOS 14 is the oldest macOS generation still listed in Apple's current security releases, and Apple continues to publish Safari updates for Sonoma and Sequoia. Supporting macOS 12 would therefore retain an avoidable browser-engine security boundary that InvisPod cannot service itself.

Review the support floor before each public release and at least quarterly. Raise it when Apple stops publishing security updates for the oldest supported major version. A lower deployment target requires a documented security exception and a tested compatibility matrix; compilation alone is not evidence of support.

## Dependency posture

The 13 September 2026 baseline has:

- zero known npm advisories in the resolved dependency graph;
- zero RustSec vulnerabilities in the resolved Cargo lockfile;
- five accepted maintenance warnings for `unic-*` crates inherited through `urlpattern` and `tauri-utils`;
- one accepted `proc-macro-error` maintenance warning and one `glib` unsoundness warning that are present in the cross-platform lockfile but absent from Keeper's resolved `aarch64-apple-darwin` dependency tree.

The five reachable maintenance warnings are accepted temporarily because InvisPod does not select those crates directly and replacing them would require replacing or patching Tauri's URL-pattern stack. They are maintenance signals, not known exploitable vulnerabilities. Re-evaluate them on every Tauri upgrade and at least quarterly. Reconsider the two non-macOS warnings before adding another platform target.

CI runs npm and RustSec audits on every push and pull request. A newly reported vulnerability is a release blocker until its reachability and remediation are documented. Warning-only advisories require an explicit disposition like the one above; they must not silently accumulate.

## Distribution gate

Local smoke bundles may be unsigned. A public download must pass all of the following:

1. The app is signed by a valid Developer ID Application identity with hardened runtime enabled.
2. `codesign --verify --deep --strict` succeeds.
3. Gatekeeper assessment succeeds.
4. Apple notarization succeeds and the ticket is stapled and validated.
5. The signed build completes the create/save/lock/unlock and clean-install encrypted-backup recovery smoke flow.

`scripts/release-macos.sh` fails closed when signing or notarization credentials are absent unless the caller explicitly requests `--no-sign`. Signing credentials remain outside the repository.

## Icon packaging

InvisPod ships the reviewed Vanishing Pod artwork as an ICNS fallback for all supported macOS versions. The editable Apple Icon Composer package is retained under `src-tauri/icons/AppIcon.icon/`, but its adaptive `Assets.car` is not part of automated builds until the project owner accepts Apple's first-run Icon Composer licence and exports a newly reviewed catalog. Release checks verify that the editable foreground, white master, generated PNG, and ICNS remain derived from the same approved source.
