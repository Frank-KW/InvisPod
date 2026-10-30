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

### Root cause — titlebar-save-status-overlap

- **Symptom:** “The `Saved` badge may cover other UI elements. Please move it to the right of the window top bar (the same line of the app name).”
- **Investigation:** Traced the status markup, workspace scroll owner, and Tauri window configuration, then reproduced the unlocked app at 900 × 600. Ruled out a stacking-index-only fix because the badge would still occupy workspace content and move independently of the native title row.
- **Cause:** `src/App.svelte:1391` previously rendered the status as a fixed overlay inside the unlocked shell while `src-tauri/tauri.conf.json:18` still used the conventional opaque title bar, leaving no real title-row slot for web content.
- **Fix:** `src-tauri/tauri.conf.json:18` now preserves native controls in overlay-title mode, while `src/App.svelte:1391` provides a draggable title row with the app name on the left and live save state on the right; `src/app.css:86` reserves that row above every scroll surface.
- **Verified:** In the isolated packaged InvisPod E2E app at 900 × 600, the native traffic lights, app name, and `Saved` badge shared one stable row in expanded and collapsed sidebar states; the native close control still completed save-and-lock and exited.
- **Left alone:** Save-queue state transitions, retry behavior, vault persistence, and the native traffic-light controls were not changed.

### Root cause — titlebar-compact-height

- **Symptom:** “The `Save` badge is too high that stretched the top bar to an abnormal height.”
- **Investigation:** Compared the supplied Retina screenshot with the packaged overlay-title window and measured the CSS row and pill sizes. Ruled out Tauri's native traffic lights as the source because they remained at normal compact coordinates while the web title row continued well below them.
- **Cause:** `src/app.css:21` reserved 52 logical pixels for the custom title row and `src/app.css:1691` gave its status pill a 31-pixel minimum height plus generous padding; at Retina scale the row occupied roughly 104 screenshot pixels.
- **Fix:** `src/app.css:21` now uses a 30-pixel title row aligned to the native traffic lights, while `src/app.css:1691` uses a 21-pixel status pill with compact spacing, type, dot, and shadow.
- **Verified:** In the isolated packaged InvisPod E2E app at 900 × 600 under Retina scaling, the traffic lights, app name, and `Saved` state fit in one normal-height row with workspace content beginning immediately below it; frontend checks, six tests, and the production build pass.
- **Left alone:** Title-bar placement, native window controls, save-state semantics, automatic dark mode, sidebar layout, and vault data were not changed.

### Root cause — titlebar-drag-acl

- **Symptom:** “The drag top bar moving app window function is not working.”
- **Investigation:** Traced the custom title row from `src/App.svelte` through its drag-region attributes and overlay window configuration, then compared the main-window capability with Tauri's generated permission schema. Ruled out missing drag markup, a non-overlay native title bar, and CSS pointer suppression because the header and title both carry `data-tauri-drag-region`, the window uses `titleBarStyle: Overlay`, and the title bar accepts pointer input.
- **Cause:** `src-tauri/capabilities/default.json:7` granted `core:default`, but Tauri's default window permission set explicitly omits the `start_dragging` command used by `data-tauri-drag-region`, so every drag request was rejected by the ACL.
- **Fix:** `src-tauri/capabilities/default.json:9` now grants the main window only `core:window:allow-start-dragging`; `src-tauri/tests/capabilities.rs` asserts that both guarded close and custom title-bar dragging retain their required permissions.
- **Verified:** The capability regression test and full Rust/frontend verification pass. In a freshly packaged isolated InvisPod E2E app, dragging the 30-pixel custom title row moved the native macOS window far enough for the screen edge to clip it; the native close control then exited the test app normally.
- **Left alone:** Title-bar dimensions and styling, the save badge, native traffic lights, guarded-close behavior, and all other window permissions were not changed.

### Root cause — password-table-overflow-cue

- **Symptom:** “Please fix this display error.” The supplied screenshots showed a full-height dark strip and clipped table slices after the password list was scrolled horizontally.
- **Investigation:** Reproduced the flat password table with 12 synthetic records in an isolated 900 × 600 packaged app and inspected the overflow cue at the initial, intermediate, and maximum scroll positions. Ruled out corrupted password rows, column widths, the sidebar, and the workspace scrollbar because the table remained structurally complete and the strip moved according to the table's horizontal offset.
- **Cause:** `src/App.svelte:1940` rendered the full-height overflow cue inside the horizontally scrolling element, so its absolutely positioned gradient participated in that scrollable coordinate space and crossed the table content as the user moved right.
- **Fix:** `src/App.svelte:1840` now gives the table a stationary viewport frame and keeps only the table inside the scroll owner; `src/app.css:1193` anchors the cue to that frame above, but outside, the scrolling content and excludes the scrollbar track from its height.
- **Verified:** Frontend diagnostics, all six unit tests, and the production build pass. In the packaged dark-mode InvisPod E2E app, the cue stayed on the viewport's right edge at 420 px of horizontal scroll with no vertical strip, then disappeared at the measured 620 px maximum while the Updated, Strength, and Actions columns rendered cleanly.
- **Left alone:** Password data, sorting, grouping, row actions, table column widths, sidebar behavior, and the established light/dark theme were not changed.

### Root cause — stale-post-rebuild-webview

- **Symptom:** “The error remains when user scroll the view horizontally.”
- **Investigation:** Compared the 15:07 screenshot with the corrected source and packaged bundle, then checked the live InvisPod process lifetime. Ruled out a failed rebuild and a missing packaged fix because the on-disk app already contained the stationary table frame and the isolated packaged E2E scenario passed at intermediate and maximum horizontal positions.
- **Cause:** The live InvisPod process had started at 14:48:55, before the corrected app was rebuilt at about 15:04. Opening the rebuilt app reused that existing process and its already-loaded WebView resources, so the old moving overflow cue remained visible even though the bundle on disk had been replaced.
- **Fix:** Closed the saved live instance through its guarded native close path and relaunched the refreshed app bundle, forcing WebKit to load the corrected resources.
- **Verified:** The stale process exited normally and the refreshed bundle started as process 92670 at 15:11:26, returning to the expected locked screen. The corrected horizontal-scroll behavior remains covered by the isolated packaged E2E verification above; final confirmation against the user's vault requires only unlocking and repeating the horizontal scroll.
- **Left alone:** Vault files, imported credentials, passwords, app source, bundle identity, and the previously packaged app and DMG were not changed.

### UX refinement — readable item table

- **Request:** “Please change this `Table view` title to All `Items`” and allow rows to use two lines when one line is not wide enough.
- **Clarified design:** The flat password list is titled **All Items**. At wide widths, each item remains a conventional seven-column row. When the table viewport is narrower, the whole row reflows into two bands: Name, Username, Category, and Group on the first; Updated, Strength, and Actions on the second. Individual field values remain single-line and ellipsize instead of wrapping internally.
- **Implementation:** `src/App.svelte` supplies the new heading and dedicated text-cell wrappers with complete-value hover titles; `src/app.css` uses a table-container query to change the semantic row layout at the point where seven columns no longer fit, without coupling the behavior to the overall window or sidebar width.
- **Verified:** Frontend diagnostics, unit tests, production build, and packaged-app visual verification are recorded after the clarified responsive-row implementation.
- **Data safety:** The isolated test used a temporary synthetic vault. The user's real vault was not unlocked, read, or modified, and the previous E2E test state was restored afterward.

### Root cause — password-table-row-reflow-interpretation

- **Symptom:** “I didn't mean ‘Name, username, and category cells automatically wrap to two lines.’ I meant put name, username, category, group in the first line, and updated, strength, and actions in the second line.”
- **Investigation:** Compared the clarification with the flat-list markup and verified both 900 × 600 and maximized packaged-app layouts. Ruled out the existing horizontal-overflow cue as the requested mechanism: the requirement concerns the structure of each item row, not multi-line text or a scroll affordance.
- **Cause:** `src/app.css:1278` applied a two-line clamp to individual text wrappers while retaining one fixed seven-column table row, so the prior implementation interpreted “two lines” at the cell-content level instead of the row-layout level.
- **Fix:** `src/app.css:1193` makes the table viewport a named size container; `src/app.css:1318` now reflows each narrow item and header into a four-field first band and a three-field second band, while `src/app.css:1280` restores single-line ellipsis inside fields.
- **Verified:** Svelte diagnostics report zero errors or warnings, all six unit tests pass, and the production build succeeds. In a fresh isolated packaged app, a synthetic item rendered Name/Username/Category/Group on band one and Updated/Strength/Actions on band two at 900 × 600, then returned to one seven-column line when maximized.
- **Left alone:** Item data, sorting, grouping, inline editing, action behavior, the wide seven-column layout, the approved theme, and the user's real vault were not changed.

### Root cause — password-table-responsive-band-alignment

- **Symptom:** “Need refine the item alignments in the table.”
- **Investigation:** Compared the supplied narrow-window screenshot with the responsive grid rules, then reproduced one synthetic item in a fresh 900 × 600 debug bundle. Ruled out incorrect grid-column mapping: each value was under the intended heading, but the second band used mismatched edge padding, top-aligned controls of different heights, and an independently right-justified action group.
- **Cause:** `src/app.css:1347` left Updated on the default 12-pixel cell inset while Name used the table's 26-pixel leading inset; `src/app.css:1368` did not vertically center the mixed-height second-band contents; and `src/app.css:1385` stretched Actions across its grid area before pushing its buttons to the far edge.
- **Fix:** `src/app.css:1347` gives the second band the same leading edge as the first, `src/app.css:1368` vertically centers Updated, Strength, and Actions, and `src/app.css:1385` anchors the action buttons directly beneath their heading.
- **Verified:** `npm run verify` reports zero Svelte errors or warnings, all six unit tests pass, and the production build succeeds. In a freshly rebuilt isolated InvisPod E2E app at 900 × 600, both bands shared column starts and vertical centers; zooming the same window confirmed the conventional seven-column layout was unchanged.
- **Left alone:** Item content, group selectors, button behavior, the responsive 4+3 field order, the wide table layout, theme, and the user's real vault were not changed. The synthetic temporary vault was removed after verification.

### Root cause — password-table-group-control-centerline

- **Symptom:** “The group dropbox has more padding or margin that they are not aligned with other elements on the same line.”
- **Investigation:** Compared the supplied close-up with the responsive grid and control rules, then reproduced a synthetic row in a freshly built 900 × 600 debug bundle. Ruled out extra Group-cell margin and oversized control padding: the dropdown retained the intended compact table-control dimensions, but its height established the first grid track while the adjacent text remained top-aligned inside that taller track.
- **Cause:** `src/app.css:1375` adjusted first-band padding without giving its four grid cells a shared cross-axis alignment, so the shorter Name, Username, and Category content sat above the Group dropdown's centerline.
- **Fix:** `src/app.css:1375` now makes all four first-band cells flex containers with `align-items: center`, matching the already-centered Updated, Strength, and Actions band while preserving the dropdown's usable target height.
- **Verified:** `npm run verify` reports zero Svelte errors or warnings, all six unit tests pass, and the production build succeeds. In a fresh isolated InvisPod E2E app at 900 × 600, Name, Username, Category, and Group shared one vertical centerline; zooming the same window confirmed the conventional seven-column table remained unchanged.
- **Left alone:** Dropdown dimensions, item content, group reassignment behavior, the 4+3 field order, wide-table styling, theme, and the user's real vault were not changed. The synthetic temporary vault was removed after verification.

### Root cause — sidebar-footer-hierarchy

- **Symptom:** “The bottom part of the left side bar is not well organised, please refine it.”
- **Investigation:** Compared the supplied collapsed-sidebar screenshot with expanded and collapsed packaged-app states at 900 × 600. Ruled out missing information: the vault health and lock action were present, but the divider, independent rows, and large decorative fragments made the footer read as loose controls rather than one security area.
- **Cause:** `src/app.css:397` separated vault health and locking with spacing alone, while the sidebar's large background fragments remained visible behind the narrow collapsed footer.
- **Fix:** `src/App.svelte:1520` groups the controls as an explicit vault-security region; `src/app.css:397` turns them into one compact security dock, and `src/app.css:1769` removes decorative fragments from the collapsed rail.
- **Verified:** The isolated packaged app showed a compact on-device health card and full lock action when expanded, and a clean two-control security dock with no competing decoration when collapsed at 900 × 600.
- **Left alone:** Navigation destinations, counts, lock semantics, and the approved Vanishing Paper icon language remain unchanged.

### Root cause — automatic-system-dark-mode

- **Symptom:** “This theme is very beautiful, we should keep using it. However, it seems lack dark mode support.”
- **Investigation:** Audited the theme tokens and every light-only literal surface, then ran the packaged app under macOS's current dark appearance. Ruled out a JavaScript preference store because Tauri already inherits the system theme and CSS can react live without adding another setting or migration.
- **Cause:** `src/app.css:1` declared `color-scheme: light` and provided only light paper/surface tokens, so WebKit had no dark palette to adopt when macOS changed appearance.
- **Fix:** `src/app.css:2076` adds a complete `prefers-color-scheme: dark` palette for chrome, workspaces, panels, controls, tables, dialogs, lock/restore states, status colors, and scrollbars while retaining graphite, warm-white, and signal-lime brand roles.
- **Verified:** The packaged InvisPod E2E app automatically opened in the Mac's dark appearance without an app restart or preference change; lock, overview, expanded sidebar, collapsed sidebar, title bar, inputs, panels, status, and focus styling remained legible at 900 × 600. The default light palette remains the unchanged base stylesheet.
- **Left alone:** The approved light-mode composition, vault data and settings schema, and OS-level appearance preference were not changed.

## Verification evidence

### 0.2.0 item-review workflow

- Added a permanent Review destination plus synchronized Overview and sidebar-footer entry points, all driven by one `needsReview` rule.
- Added a responsive Vault Checkup workspace with Weak/Fair filters, metadata search, deterministic risk ordering, masked password detail, existing generator/editor integration, deliberate per-item risk acceptance, session-only skipping, and a completion state.
- Added encrypted payload version 4 with bounded password revision metadata. Version-2, version-3, and plaintext version-1 items migrate to revision 1 with no accepted review, while metadata-only edits preserve acceptance and password edits reopen unresolved risk.
- Preserved the existing `VaultSaveQueue`, clipboard expiry, lifecycle reset, close/lock behavior, backup export/restore, offline boundary, and automatic light/dark theme.
- `npm run verify` passes with zero Svelte diagnostics, 3 test files / 9 frontend tests, and a production build. Rust verification passes 24 unit tests plus the capability integration test.
- An isolated 900 × 600 packaged E2E vault verified queue entry, keyboard confirmation dismissal and focus return, acceptance focus advancement, lock/unlock and process-restart persistence, metadata-only edit stability, password-change reopening, Strong-password completion, collapsed navigation, and scroll reset. The synthetic vault was removed; the user's vault was not opened.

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
- A fifth isolated packaged InvisPod E2E scenario verified the native overlay title row, save status placement, expanded and collapsed security dock, automatic dark appearance, and guarded native close at 900 × 600 without touching the user's live vault.
- A sixth freshly packaged InvisPod E2E scenario dragged the custom title row to move the native macOS window to the screen edge, visually confirmed the changed window position, and then exited through the native close control.
- A seventh isolated packaged InvisPod E2E scenario populated a wide password table with synthetic data, verified the overflow cue at its initial and intermediate positions, and confirmed a clean Actions column with no cue at the 620 px maximum scroll position.
- An eighth isolated packaged InvisPod E2E scenario verified **All Items** responsive rows: four fields on the first band and three operational fields on the second at 900 × 600, returning to one seven-column row when maximized.
- A ninth freshly built isolated InvisPod E2E scenario verified matching leading edges, header-to-value alignment, and vertical centering across the two responsive bands at 900 × 600, then confirmed the conventional seven-column row after zooming the window.
- A tenth freshly built isolated InvisPod E2E scenario verified that the compact Group dropdown and the three neighboring text values share one first-band centerline at 900 × 600, without changing the zoomed seven-column table.
- The unsigned 0.1.2 universal release bundle reports version/build `0.1.2`, retains bundle identifier `com.frankwong.keeper`, contains both `arm64` and `x86_64` Mach-O slices, and passes the macOS bundle verifier. Its refreshed 8,722,337-byte DMG passes `hdiutil verify` (SHA-256 `b27a71718d2a36e47e21b0c1067e015c2c01b440452fa20b666ef0d187cbb3f3`).
- The unsigned 0.2.0 universal release bundle reports version/build `0.2.0`, retains bundle identifier `com.frankwong.keeper`, contains both `arm64` and `x86_64` Mach-O slices, and passes the macOS bundle verifier. Its 8,745,653-byte DMG passes `hdiutil verify` (SHA-256 `0bc22b0e4d496cc898b82f46b6e0bd4e4d944871d76aaaa5939f553db6ae599d`).
- `npm run release:app-store:smoke` produces and verifies the separate unsigned 0.2.0 Mac App Store bundle with App Sandbox configuration and bundle identifier `com.cambtic.invispod`.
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
