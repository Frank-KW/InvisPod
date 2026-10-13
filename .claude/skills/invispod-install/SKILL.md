---
name: invispod-install
description: Install or replace InvisPod on this Mac so exactly one copy exists, at /Applications/InvisPod.app, and the new build takes over the existing vault with no data lost. Use whenever a new InvisPod build is to be installed, the owner asks which build is newest, or stray InvisPod copies need cleaning up.
---

# One InvisPod on this Mac, and every build keeps the vault

The owner's real passwords live in the vault. A build that cannot open it, or that opens a different folder, looks to the owner exactly like losing every password. Everything below exists to stop that.

**Scope:** the direct edition, app ID `com.frankwong.keeper`, on the owner's Mac.
**Non-goals:** the Mac App Store edition (`com.cambtic.invispod`) and the `InvisPod E2E` test build. By recorded design they keep separate data and move a vault only through an encrypted backup export and import (`docs/distribution.md`, "InvisPod distribution model"). The script lists them but never touches them. If one is installed, ask the owner what to do.

## The vault is found by app ID, so the app ID never changes

The vault folder is `~/Library/Application Support/com.frankwong.keeper/` (`vault.json`, `vault.previous.json`, `.keeper.lock`). `src-tauri/src/lib.rs` takes it from Tauri's `app_data_dir()`, which is named after the app ID. Settings saved in browser storage sit under `~/Library/WebKit/com.frankwong.keeper/`, also named after the app ID.

So:

- `identifier` in `src-tauri/tauri.conf.json` and `src-tauri/tauri.github.conf.json` stays `com.frankwong.keeper`. README "GitHub DMG release" records that this is deliberate. Renaming the product (`productName`) is safe. Changing the ID is not.
- Never write, move, rename or delete anything in the vault folder. Not to clean up, not to test, not to "reset".
- `npm run dev:desktop` uses the same ID, so **dev runs read and write the real vault**. Before a dev run of code that changes vault saving or loading, take a snapshot the same way the script does.

## A new build must read the vault the old build wrote

Two version numbers guard this. Check both before building:

| Layer | Where | Rule |
|---|---|---|
| Container (outside the encryption) | `VAULT_VERSION` in `src-tauri/src/crypto.rs`; `"version"` in `vault.json` | They must match. The script refuses to install if they don't. Raising `VAULT_VERSION` needs code that still reads the old version first. |
| Payload (inside the encryption) | `CURRENT_PAYLOAD_VERSION` and the `match version` arms in `src-tauri/src/schema.rs` | Never remove a version the app already reads (today: 2, 3 and 4). New versions get a migration and a test, like the existing ones. |

Then run the checks from README "Development" (`npm run verify` and `cargo test` at least). The Rust tests include the migration tests.

## Steps

1. **Ask the owner to quit InvisPod**, the installed app and any `npm run dev:desktop` run. Never kill it yourself. A running copy holds the vault lock and may be saving.
2. **Check the two rules above**: app ID unchanged, versions readable.
3. **Build the direct edition** from the repo root:
   ```bash
   RUSTUP_HOME="$PWD/.rustup" CARGO_HOME="$PWD/.cargo" PATH="$PWD/.cargo/bin:$PATH" \
   CARGO_TARGET_DIR="$PWD/src-tauri/target/github" \
   CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=false CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_DEBUG=0 \
   npm run tauri -- build --bundles app --config src-tauri/tauri.github.conf.json
   ```
   The two `BUILD_OVERRIDE` lines work around macOS 27's linker, which breaks stripped build helpers ("mis-aligned LINKEDIT string pool"). For a signed release, `npm run release:github` is the path instead. It hits the same linker bug until that fix is added to it.
4. **Check the bundle:** `bash scripts/verify-macos-bundle.sh src-tauri/target/github/release/bundle/macos/InvisPod.app`. Do this before step 5, because step 5 moves that bundle to the Trash.
5. **Install:**
   ```bash
   .claude/skills/invispod-install/invispod-install.sh install src-tauri/target/github/release/bundle/macos/InvisPod.app
   ```
   The script, in order:
   - refuses a build with the wrong app ID, an older version (unless the owner approves `--allow-downgrade`), a running InvisPod, or a vault container version the source can't read;
   - snapshots `vault.json` and `vault.previous.json` to `~/InvisPod-vault-snapshots/<time>/` and checks the copy byte for byte;
   - puts the new app at `/Applications/InvisPod.app`, and moves the old one plus every other copy of this edition (`~/Applications`, build output under `src-tauri/target`) to the Trash, unregistering each from Launch Services;
   - proves the vault files are unchanged and only one copy is left, then prints a log row.

   If it prints `STOP`, nothing after that point ran. Report the line to the owner. Don't work around it.
6. **Append the log row** to `install-log.md` next to this file.
7. **Hand over to the owner.** You cannot unlock the vault because it needs the master password. Ask the owner to open InvisPod, unlock, and check that their items are there. Only then is the take-over proven. After their first save, `vault.json` changes and the old one becomes `vault.previous.json`. That is normal.

## Commands

- `invispod-install.sh find` lists every copy, newest first (built-at time, version, app ID, binary hash, path). It is read-only. Use it to answer "which build is newest?".
- `invispod-install.sh tidy` moves every copy of this edition except `/Applications/InvisPod.app` to the Trash. Run it after any `tauri build` that makes a bundle, such as the README's `build --debug --bundles app` hand-off check, once that bundle has been verified.

## Never

- Never empty the Trash or delete a vault snapshot. Old apps and snapshots are the owner's to remove.
- Never edit the script's checks to get past a `STOP`.
- Never claim "no data lost" until the owner has unlocked the new build and seen their items.
