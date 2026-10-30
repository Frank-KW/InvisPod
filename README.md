# InvisPod

[![Verify](https://github.com/Frank-KW/InvisPod/actions/workflows/ci.yml/badge.svg)](https://github.com/Frank-KW/InvisPod/actions/workflows/ci.yml) [![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue.svg)](LICENSE) ![Platform: macOS 14+](https://img.shields.io/badge/platform-macOS%2014%2B-lightgrey)

InvisPod is a private, offline, macOS-first password vault built with Tauri v2, Svelte, and TypeScript.

Public information: [Privacy Policy](https://frank-kw.github.io/InvisPod/privacy/) · [Support](https://frank-kw.github.io/InvisPod/support/)

## Development

```bash
nvm use
npm ci
npm run dev:desktop
```

InvisPod pins Node 24.21.0, npm 11.6.2, and Rust 1.93.0. The desktop command uses the repository-local Rust installation when present.

Before handing off a change, run:

```bash
npm run verify
RUSTUP_HOME="$PWD/.rustup" CARGO_HOME="$PWD/.cargo" PATH="$PWD/.cargo/bin:$PATH" cargo test --manifest-path src-tauri/Cargo.toml --locked
RUSTUP_HOME="$PWD/.rustup" CARGO_HOME="$PWD/.cargo" PATH="$PWD/.cargo/bin:$PATH" cargo install cargo-audit --locked
RUSTUP_HOME="$PWD/.rustup" CARGO_HOME="$PWD/.cargo" PATH="$PWD/.cargo/bin:$PATH" cargo audit --file src-tauri/Cargo.lock
RUSTUP_HOME="$PWD/.rustup" CARGO_HOME="$PWD/.cargo" PATH="$PWD/.cargo/bin:$PATH" cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
npm run tauri -- build --debug --bundles app --no-sign
npm run verify:mac:bundle
```

If Rust is installed inside this project instead of your global profile, run:

```bash
export RUSTUP_HOME="$PWD/.rustup"
export CARGO_HOME="$PWD/.cargo"
export PATH="$CARGO_HOME/bin:$PATH"
```

`npm run dev:desktop` already wraps that local Rust environment setup for you, so it should be the default way to launch InvisPod during development.

## Vault safety baseline

- InvisPod validates supported vault and payload versions before unlock or restore.
- KDF parameters and file sizes are bounded before expensive decoding or derivation.
- Vault writes use a fully synced temporary file and atomic replacement. The last complete vault is retained beside it as `vault.previous.json`.
- A process lock makes one InvisPod process the vault writer; interrupted-write tests abort child processes on both sides of the atomic rename boundary.
- The UI serializes saves, exposes saved/unsaved/failed state, and prevents normal lock or close from silently discarding a failed save.
- Encrypted backups include portable settings and can be validated before activation, including on a clean installation.
- InvisPod 0.1.2 can explicitly validate and migrate an original Keeper version-1 plaintext JSON export, then immediately encrypt it under a newly chosen master password; the legacy file is never treated as an encrypted `.kpbak`.
- Expensive KDF operations are bounded, cancellable from the UI, timed out, and prevented from applying stale results.
- Native macOS sleep, screen-sleep, and session-resign events immediately shield the UI, drain pending saves, and lock the vault. If the final save fails, InvisPod fails closed by discarding only the unsaved revision before clearing secrets and locking.
- InvisPod 0.2.0 adds a fully local Vault Checkup: Weak and Fair passwords enter one encrypted review queue, can be improved or deliberately accepted for the current password revision, and reappear automatically if that password changes.

The local restart baseline is complete and has passed isolated packaged lifecycle and clean-install recovery smoke tests. Public release remains gated on signed artifacts and the final checks in [`docs/macos-release-checklist.md`](docs/macos-release-checklist.md). See [`docs/distribution.md`](docs/distribution.md) for the two-edition release model, [`docs/security-support-policy.md`](docs/security-support-policy.md) for the macOS and dependency-support policy, and [`docs/item-review-design.md`](docs/item-review-design.md) for the implemented actionable item-review workflow. Until those gates pass, do not make this build the sole store of important credentials.

## GitHub DMG release

Build a local macOS installer bundle:

```bash
npm run release:github
```

Build a universal Apple Silicon + Intel bundle:

```bash
npm run release:github:universal
```

Direct-release artifacts are written under `src-tauri/target/github/`.
The release script asks Tauri to produce the signed `.app`, verifies the release signature, then wraps it in a simple installable `.dmg` without relying on Finder AppleScript. It requires notarization credentials, submits the `.dmg` to `notarytool`, staples and validates the ticket, and asks Gatekeeper to assess the result. Use `--no-sign` only for local smoke artifacts.

The direct edition is published as [`Frank-KW/InvisPod`](https://github.com/Frank-KW/InvisPod). It deliberately retains the original `com.frankwong.keeper` bundle identifier, so users upgrading from Keeper continue to use the same app-data directory.

## Mac App Store release

Create an unsigned sandbox-configuration smoke bundle:

```bash
npm run release:app-store:smoke
```

Create the signed CambTIC package after installing the required certificates and downloading the matching Mac App Store Connect provisioning profile:

```bash
export APP_STORE_PROVISIONING_PROFILE="/path/to/InvisPod.provisionprofile"
export APP_STORE_APP_SIGNING_IDENTITY="Apple Distribution: … (7V3G5CLZS8)"
export APP_STORE_INSTALLER_SIGNING_IDENTITY="Mac Installer Distribution: … (7V3G5CLZS8)"
npm run release:app-store
```

The App Store edition uses `com.cambtic.invispod`, App Sandbox, and its own macOS container. It therefore coexists with the direct edition and receives data only through an explicit encrypted backup import.

## Signing and notarization

For a public macOS release, provide Apple signing credentials before running the release script:

- `APPLE_CERTIFICATE`
- `APPLE_CERTIFICATE_PASSWORD`
- `APPLE_API_ISSUER`
- `APPLE_API_KEY`
- `APPLE_API_KEY_PATH`

Alternatively, provide an `APPLE_NOTARY_PROFILE` created with `notarytool store-credentials`, or the `APPLE_ID`, `APPLE_PASSWORD`, and `APPLE_TEAM_ID` variables.

If you only want an unsigned local direct package, run `npm run release:github -- --no-sign`.

## Packaging notes

- Common macOS packaging is isolated in `src-tauri/tauri.macos.conf.json`, with distribution overlays in `tauri.github.conf.json` and `tauri.app-store.conf.json`; the support floor is macOS 14.
- The selected InvisPod icon is the original **Vanishing Pod** mark: a graphite capsule shell dissolving into three fragments on white. Its flattened PNG/ICNS exports and editable Icon Composer source live under `src-tauri/icons/`.
- The UI now uses local fonts so the packaged app does not depend on Google Fonts.

## Contributing and security

Contributions are welcome: see [`CONTRIBUTING.md`](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md). Report vulnerabilities privately as described in [`SECURITY.md`](SECURITY.md).

## License

InvisPod is licensed under the [Apache License, Version 2.0](LICENSE). See [`NOTICE`](NOTICE).

## Trademarks

The Apache License does not grant rights to the name "InvisPod", the Vanishing Pod icon, or the CambTIC name. Forks must use a different name and icon.
