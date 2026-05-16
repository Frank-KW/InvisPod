# Keeper

Keeper is a macOS-first password vault built with Tauri v2, Svelte, and TypeScript.

## Development

```bash
npm install
npm run dev:desktop
```

If Rust is installed inside this project instead of your global profile, run:

```bash
export RUSTUP_HOME="$PWD/.rustup"
export CARGO_HOME="$PWD/.cargo"
export PATH="$CARGO_HOME/bin:$PATH"
```

`npm run dev:desktop` already wraps that local Rust environment setup for you, so it should be the default way to launch Keeper during development.

## Release for macOS

Build a local macOS installer bundle:

```bash
npm run release:mac
```

Build a universal Apple Silicon + Intel bundle:

```bash
npm run release:mac:universal
```

Release artifacts are written to `src-tauri/target/release/bundle/`.
The release script asks Tauri to produce the signed `.app`, then wraps it in a simple installable `.dmg` without relying on Finder AppleScript.
If Apple notarization credentials are present, the script also submits the `.dmg` to `notarytool` and staples the ticket.

## Signing and notarization

For a public macOS release, provide Apple signing credentials before running the release script:

- `APPLE_CERTIFICATE`
- `APPLE_CERTIFICATE_PASSWORD`
- `APPLE_API_ISSUER`
- `APPLE_API_KEY`
- `APPLE_API_KEY_PATH`

If you only want a local ad-hoc signed build for testing, set `signingIdentity` to `"-"` in `src-tauri/tauri.macos.conf.json`.
If you only want an unsigned local package, run `npm run release:mac -- --no-sign`.

## Packaging notes

- macOS packaging is isolated in `src-tauri/tauri.macos.conf.json`.
- App icons are generated from `src-tauri/icons/app-icon.svg`.
- The UI now uses local fonts so the packaged app does not depend on Google Fonts.
