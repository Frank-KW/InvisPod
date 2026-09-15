# InvisPod distribution model

InvisPod is built from one source tree and released as two independently signed macOS editions.

| Edition | Publisher | Bundle identifier | Artifact | Local data |
| --- | --- | --- | --- | --- |
| Direct | [`Frank-KW/InvisPod`](https://github.com/Frank-KW/InvisPod) | `com.frankwong.keeper` | Signed and notarized universal DMG | Preserves the existing Keeper app-data directory |
| Mac App Store | CambTIC, team `7V3G5CLZS8` | `com.cambtic.invispod` | Sandboxed, signed installer PKG | Separate App Sandbox container |

The bundle identifiers must stay different. This prevents one edition from impersonating or overwriting the other and lets both apps be installed at once. The App Store edition must not reach into the direct edition's data directory; moving a vault between editions is an explicit encrypted backup export and import.

## Configuration boundaries

- `src-tauri/tauri.conf.json` contains the shared app configuration.
- `src-tauri/tauri.macos.conf.json` contains common macOS bundle settings.
- `src-tauri/tauri.github.conf.json` preserves the historical direct bundle identifier.
- `src-tauri/tauri.app-store.conf.json` applies the CambTIC identifier and App Store settings.
- `src-tauri/mac-app-store/InvisPod.entitlements` enables App Sandbox and read/write access only to files a user explicitly selects.
- `scripts/release-macos.sh` builds the Developer ID/notarized DMG into `src-tauri/target/github/`.
- `scripts/release-app-store.sh` validates the provisioning profile, signs the sandboxed app, and creates `release-artifacts/app-store/*.pkg`.

## GitHub release setup

The tag workflow in `.github/workflows/release-github.yml` expects these repository secrets:

- `APPLE_DEVELOPER_ID_CERTIFICATE` and `APPLE_DEVELOPER_ID_CERTIFICATE_PASSWORD`
- `APPLE_API_ISSUER`, `APPLE_API_KEY`, and `APPLE_API_PRIVATE_KEY`

Push a tag such as `v0.1.2` only after the signed local release checklist passes. The workflow creates the universal DMG and attaches it to the GitHub release.

## Mac App Store setup

Register `com.cambtic.invispod` as an explicit App ID and create a **Mac App Store Connect** provisioning profile for CambTIC team `7V3G5CLZS8`. Install an Apple Distribution (or Mac App Distribution) certificate and a Mac Installer Distribution certificate with their private keys.

The manual GitHub workflow in `.github/workflows/build-app-store.yml` expects:

- `CAMBTIC_DISTRIBUTION_CERTIFICATES` and `CAMBTIC_DISTRIBUTION_CERTIFICATES_PASSWORD`
- `CAMBTIC_INVISPOD_PROVISIONING_PROFILE`
- `CAMBTIC_APP_SIGNING_IDENTITY`
- `CAMBTIC_INSTALLER_SIGNING_IDENTITY`

The resulting PKG is a workflow artifact for verification and upload to App Store Connect. It is not published as a GitHub release asset.

Because InvisPod implements password encryption itself, `ITSAppUsesNonExemptEncryption` is declared as true. CambTIC must complete App Store Connect's export-compliance questions accurately before submission.
