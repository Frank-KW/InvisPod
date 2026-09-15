---
type: "query"
date: "2026-09-14T15:56:59.052485+00:00"
question: "Can we release this app to App Store? Did our development follow Apple's development rules?"
contributor: "graphify"
outcome: "useful"
source_nodes: ["export_backup()", "restore_backup()", "save_vault()", "VaultState"]
---

# Q: Can we release this app to App Store? Did our development follow Apple's development rules?

## Answer

Expanded from original query via vocab: [app, backup, export, file, path, restore, save, vault]. The stored graph shows export_backup(), restore_backup(), and save_vault() converging on VaultState and vault-path/file operations, so App Sandbox storage, migration, and user-selected file behavior are release-critical. The graph predates recent refactoring, so live source and built-bundle inspection remain authoritative.

## Outcome

- Signal: useful

## Source Nodes

- export_backup()
- restore_backup()
- save_vault()
- VaultState