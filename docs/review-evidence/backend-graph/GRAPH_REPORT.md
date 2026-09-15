# Graph Report - /Users/frankwong/Documents/Projects/Keeper/src-tauri/src  (2026-09-12)

## Corpus Check
- Corpus is ~1,289 words - fits in a single context window. You may not need a graph.

## Summary
- 31 nodes · 122 edges · 6 communities
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- [[_COMMUNITY_change_master_password()  create_vault()|change_master_password() / create_vault()]]
- [[_COMMUNITY_export_backup()  is_unlocked()|export_backup() / is_unlocked()]]
- [[_COMMUNITY_main.rs  build_file()|main.rs / build_file()]]
- [[_COMMUNITY_SecretKey  store_key()|SecretKey / store_key()]]
- [[_COMMUNITY_AppHandle  vault_exists()|AppHandle / vault_exists()]]
- [[_COMMUNITY_Aes256Gcm  cipher_from()|Aes256Gcm / cipher_from()]]

## God Nodes (most connected - your core abstractions)
1. `VaultState` - 14 edges
2. `change_master_password()` - 13 edges
3. `create_vault()` - 12 edges
4. `vault_path()` - 11 edges
5. `unlock_vault()` - 11 edges
6. `restore_backup()` - 11 edges
7. `store_key()` - 10 edges
8. `save_vault()` - 10 edges
9. `encrypt()` - 9 edges
10. `derive_key()` - 8 edges

## Surprising Connections (you probably didn't know these)
- `derive_key()` --references--> `KdfParams`  [EXTRACTED]
  main.rs → main.rs  _Bridges community 2 → community 0_
- `store_key()` --references--> `KdfParams`  [EXTRACTED]
  main.rs → main.rs  _Bridges community 2 → community 3_
- `encrypt()` --references--> `String`  [EXTRACTED]
  main.rs →   _Bridges community 0 → community 5_
- `export_backup()` --references--> `String`  [EXTRACTED]
  main.rs →   _Bridges community 0 → community 1_
- `vault_exists()` --references--> `String`  [EXTRACTED]
  main.rs →   _Bridges community 0 → community 4_

## Import Cycles
- None detected.

## Communities (6 total, 0 thin omitted)

### Community 0 - "change_master_password() / create_vault()"
Cohesion: 0.68
Nodes (8): change_master_password(), create_vault(), decrypt(), derive_key(), restore_backup(), unlock_vault(), Result, String

### Community 1 - "export_backup() / is_unlocked()"
Cohesion: 0.53
Nodes (6): export_backup(), is_unlocked(), lock_vault(), save_vault(), Mutex, State

### Community 2 - "main.rs / build_file()"
Cohesion: 0.70
Nodes (3): build_file(), KdfParams, VaultFile

### Community 3 - "SecretKey / store_key()"
Cohesion: 0.60
Nodes (5): SecretKey, store_key(), VaultState, Option, Vec

### Community 4 - "AppHandle / vault_exists()"
Cohesion: 0.67
Nodes (4): AppHandle, vault_exists(), vault_path(), PathBuf

### Community 5 - "Aes256Gcm / cipher_from()"
Cohesion: 0.67
Nodes (3): Aes256Gcm, cipher_from(), encrypt()

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `VaultState` connect `SecretKey / store_key()` to `change_master_password() / create_vault()`, `export_backup() / is_unlocked()`, `main.rs / build_file()`?**
  _High betweenness centrality (0.116) - this node is a cross-community bridge._
- **Why does `cipher_from()` connect `Aes256Gcm / cipher_from()` to `change_master_password() / create_vault()`, `main.rs / build_file()`?**
  _High betweenness centrality (0.067) - this node is a cross-community bridge._
- **Why does `change_master_password()` connect `change_master_password() / create_vault()` to `export_backup() / is_unlocked()`, `main.rs / build_file()`, `SecretKey / store_key()`, `AppHandle / vault_exists()`, `Aes256Gcm / cipher_from()`?**
  _High betweenness centrality (0.050) - this node is a cross-community bridge._