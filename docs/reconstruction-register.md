# Keeper reconstruction register

## R1 — P2 — Make vault state and persistence ownership explicit

Status: **implemented in the restart baseline**. Horizon: **reconstruction**. Origin: [12 September 2026 review](project-review-2026-09-12.md).

Keeper now has one explicit persistence path on each side of the Tauri boundary:

- `VaultSaveQueue` owns frontend dirty/saving/saved/failed transitions and serializes revisions into one drain loop. A new queue is constructed for each unlocked session and disposed on lock.
- `VaultService` owns the native session key, KDF material, lifecycle-lock state, operation cancellation, validation calls, backup activation, password rotation, and durable persistence.
- Rust schema, cryptography, storage, bounded operations, native lifecycle integration, and Tauri commands are separate modules.
- `ProcessLock` enforces one native writer for the app-data directory. Synced temporary files, atomic replacement, prior-vault retention, and stale-file cleanup define the disk ownership contract.
- `LockScreen`, `SecurityCurtain`, and `LifecycleShield` separate the highest-risk state transitions from the main editing view without changing frameworks.

Evidence: [frontend save owner](/Users/frankwong/Documents/Projects/Keeper/src/lib/vaultSaveQueue.ts:22), [frontend session setup](/Users/frankwong/Documents/Projects/Keeper/src/App.svelte:706), [native vault owner](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/vault.rs:44), [single-process writer](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/storage.rs:10), and [thin IPC boundary](/Users/frankwong/Documents/Projects/Keeper/src-tauri/src/lib.rs:1).

The restart does not move individual decrypted records into Rust. That remains a future architectural option, not a prerequisite for the repaired lifecycle. Any future multi-window or background-agent feature must either preserve this single-owner contract or introduce an explicit session/revision fencing design before implementation.

Affected subsystems: create/unlock/restore, editing/autosave, key rotation, lock/close/sleep, backup, and tests. The implementation addresses the recurrence risk identified by F1–F3 while retaining the existing Tauri, Rust, Svelte, and TypeScript architecture.
