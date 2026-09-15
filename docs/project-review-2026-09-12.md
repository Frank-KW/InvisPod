# Keeper development restart review — 12 September 2026

## Current-Task Boundary

Request: assess the paused project's status, security, and opportunities for refinement. This review covers the current working tree, including existing uncommitted work, dependencies, build checks, and synthetic failure probes. It does not implement fixes, change product decisions, access a personal vault, sign or publish a release, or rewrite Git history.

Risk class: high, because this application stores credentials and overwrites durable encrypted data. Existing direction: the README describes a macOS-first password vault using Tauri, Svelte, and TypeScript. No project design register, roadmap, release record, CI configuration, or existing test suite was found among tracked files. Recommendations below are proposals, not accepted decisions.

All findings are **course-correct**: follow-up work identified by an assessment, not fixes authorized in this task. Their severity describes product risk. The assessment is complete; the product is **not ready to become the sole store of real passwords**.

## Failure-Class Coverage

| Class | Coverage and evidence |
|---|---|
| Commit / visibility ordering | Checked save scheduling, successful/failed IPC, lock after save, password change before/after a pending save, and ordinary write versus temporary-file replacement. F1–F2. Process-kill and power-loss experiments deferred. |
| Duplicate actors / fencing | Checked process-local mutex use: save and password change hold it; create/unlock/restore do file work before installing the key. No cross-process file lock or revision check. Concurrent native IPC was not exercised. R1. |
| Marker / epoch identity | Checked `lastSavedPayload` on unlock, save, failure, password change, and lock. No session epoch or tracking of in-flight saves. F2. |
| Feature OFF isolation | No server rollout flags. Auto-lock enabled/disabled and backup settings omission checked by source tracing; live OS timing deferred. F5–F6. |
| Shadow / observe-only inertness | Not applicable: no shadow subsystem. |
| State-transition legality | Traced loading → create/locked → unlocked → locked, plus restore and password change. Failed save still leads to lock; create mode hides restore. F2, F6. |
| Retry / quarantine ownership | Save errors only reach the console; no retry/recovery queue or visible unsaved state. F2. |
| Snapshot is not proof | Build success is separated from runtime safety; synthetic probes reproduce specific defects. No personal-data snapshot used. |
| Untracked runtime files | Existing untracked `svelte-check-output.txt` is diagnostic output, not runtime code. Five tracked files already had uncommitted changes. |
| Admin flag-surface exposure | Not applicable: no server/admin API. |
| Discriminating evidence | Six frontend probes and three crypto/schema probes, with harness limits below. Existing `cargo test` runs zero tests. |

## 1. Current status

**A buildable functional prototype / early MVP, version 0.1.0.** It is a reasonable base for continued development, but lacks the reliability evidence and safeguards expected of a password manager.

- Last commit: `c8c4f6ef`, “Add lock view and master password”, 16 May 2026. Four commits total; no tags found.
- Existing uncommitted changes in `package-lock.json`, `src-tauri/src/main.rs`, `src/App.svelte`, `src/app.css`, and `tsconfig.json` include master-password rotation, save deduplication, settings persistence, and inline editing. These were reviewed and preserved.
- Implemented paths include create/unlock/lock, password creation/edit/deletion, groups, search/sort, password generation, strength estimates, encrypted backup export/restore, configurable inactivity lock, and master-password changes.
- The app is local: Svelte/TypeScript UI → Tauri IPC → Rust cryptography/file operations → an encrypted `vault.json` in Tauri's app-data directory. No application server, cloud sync, telemetry client, or browser extension was found in application code. The actual personal vault was not opened.
- The decrypted collection lives in the webview while unlocked. Rust holds the session encryption key; the UI sends whole JSON snapshots to save. Settings are also written to localStorage.
- Frontend: Svelte 4.2.20, TypeScript 5.9.3, Vite 5.4.21. Backend: Tauri 2.10.1, Wry 0.54.1, Argon2 0.5.3, AES-GCM 0.10.3.
- Most UI/state behavior is in a 2,117-line component, with 1,450 lines of CSS; all Rust application logic is in a 404-line file.
- macOS app/DMG packaging and optional notarization are scripted. A signed installer, fresh-machine installation, Intel/universal compatibility, and macOS 12 compatibility were not verified.
- Git history contains the original local Rust toolchain/cache: 60,655 files in the first commit, mostly `.rustup` and `.cargo`. They were subsequently removed and ignored, but `.git` is still approximately 250 MB. History cleanup is optional and requires coordination, not a prerequisite for fixing the vault.

### Checks performed

| Check | Result |
|---|---|
| `npm run check` | Pass: zero errors and warnings. |
| `npm run build` | Pass. JS bundle approximately 579.52 kB minified / 267.21 kB gzip; chunk-size warning. |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` with the repository's Rust environment | Compiles and passes, but runs **zero project tests**. |
| Frontend synthetic probes | Six observed defects reproduced from current component declarations. |
| Crypto/schema synthetic probes | Three tests pass: encryption/decryption and wrong-key/tamper/nonce rejection; acceptance of excessive resource parameters; unsupported version deserialization. |
| Live `npm audit --json` | 10 affected package entries: 4 high, 6 moderate, 0 critical. This includes transitive propagation, not 10 independently exploitable app vulnerabilities. |
| Limited tracked-text secret scan | No common private-key/token patterns matched. Not an exhaustive secret or history audit. |

Evidence and exact source hashes are in [review-evidence](/Users/frankwong/Documents/Projects/Keeper/docs/review-evidence/source-sha256.json).

## 2. Security assessment

**The encryption choices are sensible; the complete application is not yet sufficiently hardened.** A strong master passphrase and an uncompromised computer remain assumptions. This review found specific confidentiality and data-loss risks; it did not establish evidence of compromise.

Positive foundations:

- AES-256-GCM authenticates encrypted contents, with a fresh random 96-bit nonce for each encryption.
- Argon2id uses 64 MiB, 3 iterations, and 4 lanes, matching the cost parameters of RFC 9106's second recommended profile. Salt length is 32 bytes and derived key length 32 bytes. [RFC 9106](https://www.rfc-editor.org/rfc/rfc9106.html#section-4).
- A retained Rust session key uses `ZeroizeOnDrop`; the normal lock path drops it. Save and export require an unlocked key.
- Password generation uses `crypto.getRandomValues`, with no `Math.random` fallback.
- Production content security policy restricts scripts to local assets and connections to self/IPC. No raw HTML injection path was found in the component.
- Backups are encrypted; the master password itself is not stored in the vault file.

### F1 — P1 — Ordinary saves can destroy the previous vault on failure

**Horizon: course-correct.** `create_vault`, `save_vault`, and `restore_backup` use direct `fs::write`. In particular, saving truncates the sole current vault before the replacement bytes are fully written. A disk-full error, crash, or interrupted write can leave it empty or partial. Password rotation already uses temporary-file replacement, but neither path syncs the file/directory for power-loss durability.

Evidence: [save_vault](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/main.rs:202), [restore_backup](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/main.rs:244), [password replacement](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/main.rs:353). Established by source tracing, not by intentionally damaging a vault.

Correction: one persistence helper with unique temporary files, explicit owner-only permissions, write/flush/sync, atomic replacement, directory sync as appropriate, and a recoverable prior copy. Use exclusive creation for a new vault. Verify failures before/during replacement preserve either the old or complete new vault.

### F2 — P1 — Saving, locking, and password rotation disagree about what is durable

**Horizon: course-correct.** A failed save is logged to the console. `lockNow` then clears the in-memory collection regardless. The user can lose newly entered credentials without an actionable error. Closing during the 250 ms debounce window has no native close/save barrier. Once a save has started, `flushPendingSave` returns early because `saveTimer` is null; it does not wait for that operation.

The uncommitted password-change path has another concrete case: Rust re-encrypts the last file on disk, while the UI sets `lastSavedPayload` to its current, possibly unsaved contents. A pending timer can then skip those contents. This also affects edits left dirty by an earlier failed save.

Evidence: [save/lock lifecycle](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:747), [password-change success](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:684), [rotation reads disk](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/main.rs:299), [destroy handler](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:1026). Two frontend probes reproduce the loss and false-clean marker using injected IPC outcomes. Native scheduling was not tested.

Correction: track saved/dirty revision and one in-flight save promise; serialize mutations and rotation; drain pending work before key replacement/normal close. Show saving/saved/failed state and a recovery action. Locking must protect secrets without silently discarding unsaved edits; an encrypted pending snapshot is one option to evaluate. A save failure must not be “fixed” by leaving the UI unlocked indefinitely. Verify both save-before-lock and lock-during-save, failed/retried saves, close, and edits during rotation.

### F3 — P1 — Restore validates encryption before replacement, but not the payload schema

**Horizon: course-correct.** Rust checks that a backup decrypts to UTF-8, then overwrites the live vault. It never validates the decrypted JSON structure. The UI silently substitutes demo contents for malformed JSON/missing arrays and filters invalid entries. Its item predicate accepts records missing fields later required by search/rendering. The outer and inner version numbers are not enforced.

This requires a decryptable backup or old/future data with an incompatible payload; random corruption of authenticated ciphertext is correctly rejected. Valid encryption is not proof that the contents are a valid Keeper vault.

Evidence: [restore order](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/main.rs:242), [payload fallback](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:629), [partial validators](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:200). Probes show invalid/future payloads become demo data and incomplete entries pass validation.

Correction: validate supported container/payload versions, all field types, IDs, references, and size limits before replacing anything. Introduce explicit migrations; reject unsupported formats with a recoverable error. Restore to a staged vault, show a summary, retain the previous vault, then activate it. Never silently convert an unreadable personal vault into starter data.

### F4 — P2 — Backup-controlled KDF costs can exhaust resources

**Horizon: course-correct.** Imported JSON supplies Argon2 memory/time/parallelism costs and arbitrarily large encoded fields. Library validation only checks whether parameters are technically valid. It accepts, for example, 4 GiB of memory or one million iterations; Keeper has no application cap before derivation. A crafted backup selected by the user—or locally modified vault header—can freeze or terminate the app without knowing the password.

Evidence: [derive_key](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/main.rs:63), [unlock](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/main.rs:168), [restore](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/main.rs:226). The probe checks acceptance without allocating large memory or running excessive iterations.

Correction: bound file/decoded sizes and KDF costs before allocation; validate nonce/salt lengths before expensive work; move derivation off the UI thread with a bounded operation lifecycle. Reject out-of-policy inputs rather than silently clamping parameters and deriving the wrong key.

### F5 — P2 — Locking leaves secrets in secondary locations

**Horizon: course-correct.** Clipboard copies have no expiration or cleanup on lock. `generatedPassword` is retained after lock, including when it was used as a saved credential. A partially entered backup password can also remain because the ordinary lock reset does not clear restore state. Rust master-password strings and plaintext buffers use normal allocation rather than automatic wiping; only some key copies are explicitly erased, and the crypto libraries' optional zeroization is not enabled in the resolved feature tree.

Evidence: [clipboard](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:916), [lock reset](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:643), [generated password use](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:939), [Rust plaintext](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/main.rs:184). A probe confirms clipboard/generated-value retention. No memory-forensics claim is made; JavaScript cannot promise deterministic erasure of all copies.

Correction: clear all secret-bearing UI state, use Rust zeroizing wrappers on success/error paths, and review crypto feature support. Use native clipboard controls with expiry and change-count/ownership checks so cleanup does not erase a later unrelated copy. Define behavior for clipboard history/Universal Clipboard. Add native lock-on-sleep/session-lock behavior: current auto-lock is only a webview inactivity timer, with no observed OS session/sleep hook. Mask password editor inputs by default as well.

### F6 — P2 — Backup recovery is incomplete on a fresh installation

**Horizon: course-correct.** A machine without a vault enters `createMode`, but restore is rendered only when `!createMode`. The user must create a throwaway vault before being able to restore. Export also omits `settings`, even though ordinary saves include them and the UI says all settings are exported. Restoring on another machine therefore loses custom behavior, including the chosen auto-lock timeout. The displayed “readable JSON” description conflicts with the encrypted `.kpbak` output.

Evidence: [first-run state](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:1009), [restore visibility](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:1202), [export payload](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:948), [backup wording](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:1939). Export omission reproduced; first-run visibility established from the template.

Correction: offer Create and Restore at first run; use one versioned payload serializer; state which settings are portable; make backup text accurate. Verify a full export → clean installation → restore round trip, including settings and the backup's own password after master-password rotation.

### F7 — P2 — Saving changes the exact credential

**Horizon: course-correct.** `entryPassword.trim()` strips leading/trailing whitespace from a pasted password. Those characters can be part of the real credential; the stored value will then fail authentication. Passwords must be preserved verbatim.

Evidence: [savePassword](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:418). Reproduced with a synthetic whitespace-delimited value.

Correction: preserve password bytes/characters exactly; separate empty-input validation from normalization. Add a save/reload/copy round-trip test for whitespace and Unicode.

### F8 — P2 — The dependency baseline needs a supported update path

**Horizon: course-correct.** Live npm audit reports 10 affected package entries: high severity for Vite, PostCSS, nanoid, and brace-expansion; six moderate entries including transitive propagation. Vite 5 is outside the maintainer's supported ranges. [Vite support policy](https://vite.dev/releases).

The number is not a remote vault-compromise verdict. Several Svelte findings concern SSR, which this client does not use; a DOM-clobbering advisory needs an injection opportunity not identified here. The Vite `.map` disclosure advisory concerns a development server and has network-exposure conditions; this configuration does not set `server.host`. A high Vite advisory is Windows-specific. Other findings concern build-time inputs. [Vite advisory](https://github.com/vitejs/vite/security/advisories/GHSA-4w7w-66w2-5vf9), [Svelte advisory](https://github.com/sveltejs/svelte/security/advisories/GHSA-rcqx-6q8c-2c42).

Evidence: [full npm audit](/Users/frankwong/Documents/Projects/Keeper/docs/review-evidence/npm-audit.json), [lockfile](/Users/frankwong/Documents/Projects/Keeper/package-lock.json), [dev configuration](/Users/frankwong/Documents/Projects/Keeper/vite.config.ts:14).

Correction: upgrade Svelte/Vite/plugin together to a compatible supported combination, update Rust/Tauri dependencies in a separate reviewable change, and add recurring advisory checks. Recheck actual platform/reachability, not only severity counts. A complete current RustSec scan was **not performed**; selected upstream advisories were inspected, which is not equivalent to `cargo audit`. OS WebKit security also depends on the user's macOS version.

### F9 — P2 — There is no regression or release-verification baseline

**Horizon: course-correct.** No project tests, test runner script, or CI workflow were found. `cargo test` reports zero tests. Packaging scripts exist, but passing compilation does not verify save/recovery behavior, clipboard access, sleep/quit behavior, or a signed fresh installation.

Evidence: [package scripts](/Users/frankwong/Documents/Projects/Keeper/package.json:6), [cargo-test output](/Users/frankwong/Documents/Projects/Keeper/docs/review-evidence/cargo-test.log), [release script](/Users/frankwong/Documents/Projects/Keeper/scripts/release-macos.sh:85).

Correction: add focused persistence/crypto/migration tests and synthetic end-to-end vault tests; run checks on a clean checkout in CI with pinned supported Node/Rust versions. Require a signed/notarized install-and-recovery smoke test before public distribution. Keep signing secrets outside the repository.

## Decision Change Report

All F1–F9 and reconstruction R1 are classified as `notDecisionChange`: this review diagnoses existing behavior and proposes follow-ups; it adopts no product change. No historical decision register or doer declaration was available, so prior intent beyond the README was not inferred from code.

```yaml
dcrVersion: 5
role: auditor
lane: direct
task: "keeper-restart-review-2026-09-12"
round: 1
changes: []
```

Auditor rows: 0 demonstrable decision changes, 0 matched doer declarations, 0 contested rows; 0 escalated, 0 held, 0 referred. These counts do not prove that historical development made no decisions.

## 3. Recommended refinement sequence

| Order | Work | Completion evidence |
|---|---|---|
| 1 — Establish a reproducible baseline | Preserve/review the current uncommitted work, document current behavior, pin the development toolchain, and upgrade dependency groups in small changes. | Clean checkout passes frontend checks, Rust tests, and a native smoke test; advisories triaged by reachable path. |
| 2 — Protect every write and recovery path | Fix F1–F4 and F7; share validation/persistence code; add visible save status, safe rotation, and staged restore. | Forced write failure/crash, delayed save/lock/quit, malformed/future backup, wrong password, and exact credential round trips all preserve correct data. |
| 3 — Complete local security and backup UX | Fix F5–F6; native lock lifecycle; clipboard expiry; empty-vault onboarding with Create/Restore; remove demo reset from ordinary personal-data flows. | Synthetic vault survives restart and fresh-machine restore with settings; lock removes secret-bearing UI state and behaves correctly across sleep/session lock. |
| 4 — Make development sustainable | Extract a vault/session controller and reusable editors/views; split Rust crypto, schema, storage, and command modules. See R1. Add CI and installer checks. | One documented save/session path, focused tests, small reviewable UI changes, and verified signed distribution. |
| 5 — Add product value after the safety baseline | Consider exact site URLs, notes, duplicate/reused-password checks, keyboard-first search and copy, trash/undo, and supported-format import. Evaluate Touch ID separately. | Each addition has a clear user workflow and preserves the vault invariants. |

My recommendation is to **keep Tauri/Rust and Svelte**, and refactor incrementally. The current problems are mostly bounded lifecycle, validation, and persistence defects; a framework rewrite would not resolve them by itself. Native modules are appropriate for macOS lifecycle/clipboard/biometric integration. Cloud sync, sharing, autofill extensions, and recovery services should be separate product decisions because they enlarge the trust and compatibility boundaries.

The first milestone should be: **a local vault that never silently loses an acknowledged edit, rejects invalid imports before replacement, restores successfully on a clean machine, and has verified locking behavior.** Feature expansion should follow that milestone.

## Evidence limits and artifacts

- [Frontend probes](/Users/frankwong/Documents/Projects/Keeper/docs/review-evidence/frontend-probes.cjs) reuse component declarations with IPC, timers, clipboard, and strength scoring stubbed; Svelte rendering/reactivity is omitted. They prove the isolated logic under controlled outcomes, not full native UI behavior. They assert existing defects intentionally.
- [Backend probes](/Users/frankwong/Documents/Projects/Keeper/docs/review-evidence/backend-probes.py) compile unchanged crypto helpers into a temporary fixture crate. They do not exercise Tauri commands, file replacement, or a user's vault. Fixture-only dead-code warnings are expected.
- No full native GUI run, penetration test, memory inspection, OS event test, kill-during-write test, or signed-installer test was performed. No claim of complete security certification is made.
- The Graphify map covers only the small Rust backend: 31 nodes, 122 edges, six communities, zero semantic-extraction tokens. Diagnostics flagged eight dangling endpoints and 18 merged same-endpoint edges. It is an incomplete navigation aid, not evidence for a security verdict; findings above were verified against source and probes.
- Review source hashes, logs, npm advisory output, and graph artifacts are retained under `docs/review-evidence`. Existing application source and uncommitted edits were preserved. Builds regenerated ignored artifacts only.

## Decision Change Report

```yaml
dcrVersion: 5
role: doer
lane: direct
task: "keeper-restart-review-2026-09-12"
round: 1
changes: []
```

No decision approval is required for this completed assessment; the proposed implementation sequence has not been adopted or executed.
