# Keeper development restart — 13 September 2026

**Status:** Local restart scope complete. Public release remains blocked on Apple signing/notarization credentials and the final signed-artifact checklist.

**Source review:** [Keeper development restart review](project-review-2026-09-12.md)

## Objective and boundary

Resume Keeper development from the review's safety-first sequence without replacing the Tauri/Rust and Svelte architecture or overwriting the pre-existing uncommitted feature work. The restart closes findings F1–F9, implements reconstruction item R1, and completes the immediate I1 icon redesign. New product features proposed in the review remain proposals rather than restart tasks.

The repository's `local` remote is a reachable bare Git repository at `/Users/frankwong/git/keeper.git`; its `main` branch is configured and currently up to date. No commit or push was performed by this restart task.

## Completed implementation

### Durable vault and explicit ownership

- Split the Rust backend into schema, cryptography, storage, bounded-operation, vault-service, native-lifecycle, and thin Tauri-command modules.
- Added a one-writer process lock with owner-only lock data and clear conflict reporting.
- Replaced direct writes with synced temporary files, atomic replacement, directory syncing, prior-vault retention, and startup cleanup limited to Keeper's stale temporary patterns.
- Added child-process crash probes that abort immediately before and after the rename boundary and prove that either the current or previous vault remains complete.
- Centralized native session-key ownership and ensured create, unlock, restore, password rotation, save, export, and lock share one validation and persistence contract.
- Retained a single frontend save owner with serialized dirty revisions, visible saved/unsaved/saving/failed states, retry, close draining, and safe manual or idle lock behavior.
- Password rotation now encrypts the current drained payload. Exact password values, including leading/trailing or all-whitespace strings, survive save and recovery.

### Validation, recovery, and bounded work

- Enforced supported container/payload versions, field/reference validation, file and payload limits, base64/decoded-size limits, and KDF bounds before derivation.
- Added one-at-a-time KDF scheduling, queue and execution timeouts, cancellation controls, and generation fencing so cancelled or timed-out work cannot install a key or activate a backup.
- Moved Argon2 work off the async/UI path onto a bounded blocking worker.
- Added staged encrypted-backup inspection and clean-install restore. Backups include settings, and restore retains the previously complete vault when replacing an existing one.
- Removed demo-data substitution from personal-data failure paths; new vaults start empty.

### Secret lifecycle

- Masked password editor fields by default and migrated clipboard access to the native Tauri plugin.
- Clipboard data copied by Keeper expires after 30 seconds only when Keeper can confirm that the clipboard still contains the same value.
- Added native macOS observers for system sleep, screen sleep, and session resign-active notifications.
- On those events, Keeper immediately shows a non-secret lifecycle shield, cancels KDF work, drains the last permitted save, clears frontend secret-bearing state, and locks the native session key. If that final save fails, Keeper fails closed and discards only the unsaved revision rather than revealing decrypted state after the session resumes.
- Added a debug-only native event injector gated by an isolated E2E data directory so the actual Objective-C → Rust → Tauri → Svelte lifecycle path can be tested safely.

### Sustainable development and distribution

- Pinned Node 24.21.0, npm 11.6.2, and Rust 1.93.0; aligned supported frontend and Tauri dependency groups and regenerated both lockfiles.
- Added CI for Svelte diagnostics, frontend tests/build, npm audit, Rust formatting/strict Clippy/tests/audit, unsigned macOS packaging, and bundle verification.
- Extracted `LockScreen`, `SecurityCurtain`, and `LifecycleShield`; retained the main editing surface while removing its most security-sensitive state views.
- Corrected the Svelte 5 application entry point to use `mount`, fixing the packaged blank-window/effect-orphan failure discovered during GUI verification.
- Raised the deployment target to macOS 14 and documented the quarterly OS/WebKit and dependency-review policy.
- Added a fail-closed macOS release script and structural bundle verifier. A signed release requires Developer ID, Gatekeeper, notarization, stapling, and clean-install checks.

### I1 — Cipher Core app icon

- Produced and compared Cipher Core, Secure Portal, and Data Prism concepts at 16, 32, 64, 128, 256, 512, and 1024 pixels.
- Selected Cipher Core for its stronger security silhouette and small-size contrast.
- Retained the editable SVG layers, flattened master, Icon Composer package, generated adaptive `Assets.car`, ICNS fallback, platform PNGs, appearance renders, hashes, rationale, and before/after sheet.
- Configured `CFBundleIconName=AppIcon`, an ICNS fallback, and source/output verification before bundling.
- Verified the packaged icon in Finder. Dock, Spotlight, and app-switcher checks are intentionally repeated on the final signed artifact because icon caching can differ by installed bundle identity.

Tauri 2.11 currently hits the upstream Xcode `actool` crash when compiling `.icon` packages directly. Keeper uses the supported precompiled asset-catalog route and verifies that its source hashes and `AppIcon` renditions match before every bundle.

## 0.1.2 legacy plaintext import patch

- Added an explicit, visibly warned import path for Keeper's original version-1 plaintext JSON exports. The path strictly validates the historical schema, migrates it to payload version 3 with a five-minute auto-lock default, encrypts it under a newly chosen master password, and atomically installs it while retaining any existing encrypted vault.
- The existing authenticated `.kpbak` inspection and restore path remains separate and unchanged. Keeper does not silently reinterpret arbitrary JSON as an encrypted backup.

### Root cause — legacy-plaintext-backup-import

- **Symptom:** “Please upgrade Keeper 0.1.1 to 0.1.2 to accept this kind of JSON backup file so that I can import it into the new Keeper app for immediate safety.”
- **Investigation:** Compared the supplied version-1 shape with the original `fa1e60e9` exporter and the current schema/restore boundary; confirmed that the historical export intentionally wrote readable JSON, and ruled out merely adding version 1 to the encrypted payload parser because the file has no salt, nonce, ciphertext, or authentication tag.
- **Cause:** `src-tauri/src/vault.rs` routed every restore through encrypted-container parsing, while `src-tauri/src/schema.rs` accepted only decrypted payload versions 2 and 3, leaving the original version-1 export without a migration boundary.
- **Fix:** `src-tauri/src/schema.rs` now strictly validates and migrates the exact version-1 schema; `src-tauri/src/vault.rs` encrypts the migrated payload through the existing bounded KDF and atomic replacement path; `src/lib/LockScreen.svelte` presents a distinct warning and new-password confirmation flow.
- **Verified:** Synthetic version-1 schema migration, malformed-input rejection, exact-password preservation, encryption, password enforcement, previous-vault retention, and reopen tests pass; frontend format-detection tests and Svelte diagnostics pass. The unsigned 0.1.2 universal app and DMG also pass the packaging checks below.
- **Left alone:** The encrypted `.kpbak` format and restore path, the user's live vault and backup files, and the signed/notarized release gate were not changed.

## 0.1.2 UI follow-up patch

### Root cause — lock-screen-scroll

- **Symptom:** “The view on the first two screenshots has no way to scroll when the content larger than the height of the app window.”
- **Investigation:** Inspected the shared viewport shell and lock-screen styles, then reproduced the expanded legacy-import form with a synthetic backup in an isolated 900 × 600 Keeper E2E app. Ruled out the restore disclosure and backend preview as the cause because their full content remained present in the accessibility tree while the viewport clipped it.
- **Cause:** `src/app.css:1568` — the fixed lock surface inherited the page's suppressed overflow and vertically centered an arbitrarily tall card without owning a vertical scrolling region.
- **Fix:** `src/app.css:1568` now gives the lock surface contained vertical scrolling, dynamic viewport sizing, visible scrollbar treatment, and safe centering that falls back to top alignment for tall content.
- **Verified:** In the isolated packaged Keeper E2E app at 900 × 600, the synthetic legacy form scrolled from the title to the password fields, preview, and final import controls; `npm run check` reports zero errors or warnings.
- **Left alone:** Backup validation, encryption, restore commands, and the user's real imported vault were not touched.

### Root cause — sidebar-navigation-redesign

- **Symptom:** “On the second screenshot, the left side bar need redesign.”
- **Investigation:** Compared the supplied unlocked-vault screenshot with the live sidebar markup and tested expanded and collapsed states at 900 × 600. Ruled out missing navigation data: all destinations and counts were present, but letter tiles, duplicated count emphasis, and the narrow wrapping profile footer weakened hierarchy and scanability.
- **Cause:** `src/App.svelte:1442` — the sidebar encoded navigation with generic letter badges and a cramped personal footer rather than semantic icons, a clear vault hierarchy, and a stable local-security action area.
- **Fix:** `src/App.svelte:1442` and `src/app.css:56` now provide a macOS-oriented icon navigation rail, restrained cyber detailing, a stronger active indicator, meaningful counts, a local-vault health footer, a full-width lock action, and refined 244 px/72 px expanded and collapsed layouts.
- **Verified:** The isolated packaged Keeper E2E app displayed the redesigned sidebar correctly in both expanded and collapsed states at 900 × 600; navigation remained accessible by name, the footer stayed visible, and `npm run verify` passed all 6 frontend tests plus the production build.
- **Left alone:** Workspace content, section behavior, vault data, save/lock semantics, and the existing cyber app-icon assets were not changed.

### Root cause — red-window-close-acl

- **Symptom:** “the red close app button on the app window is still not working that I have to use ‘right click on docker icon -> click Quit option on the menu’ to close the app.”
- **Investigation:** Reproduced the exact `plugin:window|destroy not allowed by ACL` failure from the supplied screenshot and traced the guarded close handler through save, clipboard clearing, vault lock, and final window destruction. Ruled out a damaged vault, a second running Keeper copy, and the rebuild overwriting a live process because Dock Quit succeeds and the imported data survives relaunch.
- **Cause:** `src/App.svelte:1233` deliberately finishes the guarded close with `appWindow.destroy()`, while `src-tauri/capabilities/default.json:7` granted only `core:default`, whose window permission set does not include `destroy`.
- **Fix:** `src-tauri/capabilities/default.json:8` now grants the main window the narrow `core:window:allow-destroy` permission; `src-tauri/tests/capabilities.rs` guards that permission and its main-window scope against regression.
- **Verified:** The capability regression test passes alongside all 23 Rust unit tests, strict Clippy, formatting, and frontend verification. In a packaged Keeper E2E app using a fresh synthetic vault under macOS's temporary directory, clicking the native red close button completed save-and-lock and exited the process without the ACL recovery curtain; the refreshed unsigned universal app and DMG pass the packaging checks below.
- **Left alone:** The save-before-close sequence, lock recovery curtain, Dock Quit behavior, vault contents, and all broader window permissions were not changed.

## Verification evidence

- `npm run check`: zero errors and warnings.
- `npm test`: 6 lifecycle and backup-format tests pass.
- `npm run build`: passes; the existing JavaScript chunk-size warning remains non-blocking.
- `cargo test --manifest-path src-tauri/Cargo.toml --locked`: 23 unit tests and 1 capability integration test pass.
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings`: passes.
- Rust tests cover schema/crypto limits, exact credentials, create/save/export/lock/unlock, password rotation, clean-install backup/settings recovery, lifecycle save/lock behavior, real blocking-operation cancellation/timeouts, exclusive process locking and owner-only lock permissions, stale-file cleanup, and pre/post-rename child-process aborts.
- An isolated packaged GUI scenario created a vault, saved a synthetic whitespace-sensitive credential, received the native lifecycle event, locked, reopened, and recovered the newest data.
- A second isolated clean data directory inspected and activated the encrypted backup from first-run UI, then recovered the credential and settings.
- A third isolated 900 × 600 packaged UI scenario exercised a tall legacy-import preview end to end, confirmed vertical scrolling to the final controls, and checked the redesigned sidebar in expanded and collapsed states without touching the user's live vault.
- A fourth packaged Keeper E2E scenario created a fresh synthetic vault in macOS's temporary directory, clicked the native red close control while unlocked, and confirmed the process exited after save-and-lock without showing the ACL recovery curtain.
- The unsigned 0.1.2 universal release bundle reports version/build `0.1.2`, retains bundle identifier `com.frankwong.keeper`, contains both `arm64` and `x86_64` Mach-O slices, and passes the macOS bundle verifier. Its 10,848,597-byte DMG passes `hdiutil verify` (SHA-256 `ec296e5f3f402f417a6f76aa49619a103e87765d8974aa77f06c883893f623f4`).
- `npm audit`: zero known advisories in the resolved dependency graph on 14 September 2026.
- `cargo audit`: zero known vulnerabilities on 14 September 2026. Five reachable `unic-*` maintenance warnings are temporarily accepted through Tauri; the `proc-macro-error` and `glib` warnings are lockfile-only for the macOS target. See [the security policy](security-support-policy.md).

## Finding status

| Review item | Final restart status |
|---|---|
| F1 durable writes | Addressed with synced atomic replacement, prior-vault retention, scoped cleanup, failure injection, and pre/post-rename child-process abort tests. |
| F2 save/lock/rotation lifecycle | Addressed with a serialized frontend save owner, retry/visibility, drained rotation, native lifecycle coordination, unit tests, and packaged GUI evidence. |
| F3 restore schema safety | Addressed with strict validation/versioning, staged review, bounded input, atomic activation, and prior-vault retention. |
| F4 resource exhaustion | Addressed with file/payload/KDF bounds, one-at-a-time scheduling, queue/execution timeouts, cancellation, and stale-result fencing. |
| F5 secondary secrets | Addressed with UI-state clearing, Rust zeroization, masked editors, owned-clipboard expiry, and native macOS lock events. |
| F6 clean-install recovery | Addressed with first-run restore, encrypted wording, settings round-trip, and isolated packaged recovery evidence. |
| F7 exact credentials | Addressed and regression-tested through save, unlock, and recovery. |
| F8 dependencies | Supported versions installed; audits have zero known vulnerabilities; warning dispositions and the macOS/WebKit floor are documented. |
| F9 verification baseline | CI, focused unit tests, native packaged GUI tests, universal packaging, and unsigned bundle checks are implemented. Signed/notarized acceptance remains the external release gate. |
| R1 ownership reconstruction | Implemented through `VaultSaveQueue`, `VaultService`, backend module boundaries, extracted state views, and cross-process writer enforcement. |
| I1 cyber-forward icon | Completed with three concepts, selected layered production art, appearance/size evidence, adaptive and legacy assets, and packaged Finder verification. |

## Remaining release gate

No autonomous code or design task from the restart plan remains. The public-release gate needs credentials that are deliberately not stored in the repository:

1. Provide a valid Developer ID Application identity and notarization credentials.
2. Run `npm run release:mac:universal` without `--no-sign`.
3. Complete [the signed macOS release checklist](macos-release-checklist.md), including installed Finder, Dock, Spotlight, app-switcher, native sleep/session-lock, and clean-install recovery checks.

This is the recommended next task once the credentials are available. Until it passes, the unsigned local build is a development artifact, not a public password-vault release.
