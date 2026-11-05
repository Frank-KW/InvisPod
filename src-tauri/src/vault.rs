use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rand::{rngs::OsRng, RngCore};
use serde::Serialize;
use subtle::ConstantTimeEq;
use zeroize::{ZeroizeOnDrop, Zeroizing};

use crate::crypto::{
    build_vault_file, decrypt, derive_key, encrypt, parse_vault_file, standard_kdf, KdfParams,
    KEY_LEN, MAX_CONTAINER_BYTES, SALT_LEN,
};
use crate::operations::OperationController;
use crate::schema::{
    validate_and_migrate_legacy_backup, validate_and_normalize_payload, ValidatedPayload,
};
use crate::storage;

const MIN_PASSWORD_LEN: usize = 8;

#[derive(ZeroizeOnDrop)]
struct SecretKey([u8; KEY_LEN]);

#[derive(Default)]
struct VaultState {
    key: Option<SecretKey>,
    salt: Option<Vec<u8>>,
    kdf_params: Option<KdfParams>,
    lifecycle_lock_reason: Option<String>,
}

struct OpenedVault {
    key: Zeroizing<[u8; KEY_LEN]>,
    salt: Vec<u8>,
    kdf_params: KdfParams,
    payload: ValidatedPayload,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPreview {
    pub group_count: usize,
    pub item_count: usize,
}

pub struct VaultService {
    path: PathBuf,
    state: Mutex<VaultState>,
    operations: OperationController,
    default_kdf: KdfParams,
}

impl VaultService {
    pub fn new(data_directory: PathBuf) -> Result<Self, String> {
        Self::new_with_kdf(data_directory, standard_kdf())
    }

    fn new_with_kdf(data_directory: PathBuf, default_kdf: KdfParams) -> Result<Self, String> {
        storage::secure_directory(&data_directory)?;
        storage::cleanup_stale_files(&data_directory, "vault.json")?;
        Ok(Self {
            path: data_directory.join("vault.json"),
            state: Mutex::new(VaultState::default()),
            operations: OperationController::default(),
            default_kdf,
        })
    }

    pub fn exists(&self) -> bool {
        self.path.exists()
    }

    pub fn is_unlocked(&self) -> bool {
        self.state
            .lock()
            .map(|state| state.key.is_some() && state.lifecycle_lock_reason.is_none())
            .unwrap_or(false)
    }

    pub fn pending_lifecycle_lock(&self) -> Option<String> {
        self.state
            .lock()
            .ok()
            .and_then(|state| state.lifecycle_lock_reason.clone())
    }

    pub fn request_lifecycle_lock(&self, reason: String) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        if state.key.is_none() || state.lifecycle_lock_reason.is_some() {
            return false;
        }
        self.operations.cancel();
        state.lifecycle_lock_reason = Some(reason);
        true
    }

    pub fn cancel_operation(&self) -> Result<(), String> {
        let _state = self
            .state
            .lock()
            .map_err(|_| "Vault state is unavailable.")?;
        self.operations.cancel();
        Ok(())
    }

    pub fn lock(&self) -> Result<(), String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "Vault state is unavailable.")?;
        self.operations.cancel();
        state.key = None;
        state.salt = None;
        state.kdf_params = None;
        state.lifecycle_lock_reason = None;
        Ok(())
    }

    pub async fn create(
        &self,
        master_password: String,
        initial_payload: String,
    ) -> Result<(), String> {
        validate_password(&master_password, "Master password")?;
        self.ensure_security_operation_available()?;
        if self.path.exists() {
            return Err("A vault already exists on this machine.".into());
        }

        let path = self.path.clone();
        let kdf = self.default_kdf.clone();
        let ticket = self.operations.current();
        let (opened, contents) = self
            .operations
            .run_blocking(ticket, move || {
                let master_password = Zeroizing::new(master_password);
                let initial_payload = Zeroizing::new(initial_payload);
                let payload = validate_and_normalize_payload(&initial_payload)?;
                let mut salt = vec![0u8; SALT_LEN];
                OsRng.fill_bytes(&mut salt);
                let key = Zeroizing::new(derive_key(&master_password, &salt, &kdf)?);
                let contents = encrypt_payload(&payload.json, &key, &salt, &kdf)?;
                Ok((
                    OpenedVault {
                        key,
                        salt,
                        kdf_params: kdf,
                        payload,
                    },
                    contents,
                ))
            })
            .await?;

        let mut state = self.lock_state_for_result(ticket)?;
        if path.exists() {
            return Err("A vault already exists on this machine.".into());
        }
        storage::create_new_atomic(&path, contents.as_bytes())?;
        install_key(&mut state, &opened);
        Ok(())
    }

    pub async fn unlock(&self, master_password: String) -> Result<String, String> {
        self.ensure_security_operation_available()?;
        let path = self.path.clone();
        let ticket = self.operations.current();
        let opened = self
            .operations
            .run_blocking(ticket, move || {
                let master_password = Zeroizing::new(master_password);
                let raw = storage::read_utf8_limited(&path, MAX_CONTAINER_BYTES)?;
                decrypt_and_validate(&raw, &master_password, "Vault file")
            })
            .await?;
        let payload = opened.payload.json.clone();
        let mut state = self.lock_state_for_result(ticket)?;
        install_key(&mut state, &opened);
        Ok(payload)
    }

    pub fn save(&self, payload: String) -> Result<(), String> {
        let payload = Zeroizing::new(payload);
        let payload = validate_and_normalize_payload(&payload)?;
        let state = self
            .state
            .lock()
            .map_err(|_| "Vault state is unavailable.")?;
        let (key, salt, kdf) = unlocked_material(&state, true)?;
        let contents = encrypt_payload(&payload.json, key, salt, kdf)?;
        storage::replace_atomic(&self.path, contents.as_bytes())
    }

    pub async fn inspect_backup(
        &self,
        master_password: String,
        backup_json: String,
    ) -> Result<BackupPreview, String> {
        self.ensure_security_operation_available()?;
        let ticket = self.operations.current();
        let opened = self
            .operations
            .run_blocking(ticket, move || {
                let master_password = Zeroizing::new(master_password);
                decrypt_and_validate(&backup_json, &master_password, "Backup file")
            })
            .await?;
        Ok(BackupPreview {
            group_count: opened.payload.group_count,
            item_count: opened.payload.item_count,
        })
    }

    pub async fn inspect_legacy_backup(
        &self,
        backup_json: String,
    ) -> Result<BackupPreview, String> {
        self.ensure_security_operation_available()?;
        let ticket = self.operations.current();
        let payload = self
            .operations
            .run_blocking(ticket, move || {
                let backup_json = Zeroizing::new(backup_json);
                validate_and_migrate_legacy_backup(&backup_json)
            })
            .await?;
        let _state = self.lock_state_for_result(ticket)?;
        Ok(BackupPreview {
            group_count: payload.group_count,
            item_count: payload.item_count,
        })
    }

    pub async fn restore(
        &self,
        master_password: String,
        backup_json: String,
    ) -> Result<String, String> {
        self.ensure_security_operation_available()?;
        let ticket = self.operations.current();
        let (opened, contents) = self
            .operations
            .run_blocking(ticket, move || {
                let master_password = Zeroizing::new(master_password);
                let opened = decrypt_and_validate(&backup_json, &master_password, "Backup file")?;
                let contents = encrypt_payload(
                    &opened.payload.json,
                    &opened.key,
                    &opened.salt,
                    &opened.kdf_params,
                )?;
                Ok((opened, contents))
            })
            .await?;

        let payload = opened.payload.json.clone();
        let mut state = self.lock_state_for_result(ticket)?;
        persist_replacement(&self.path, &contents)?;
        install_key(&mut state, &opened);
        Ok(payload)
    }

    pub async fn restore_legacy_backup(
        &self,
        new_master_password: String,
        backup_json: String,
    ) -> Result<String, String> {
        validate_password(&new_master_password, "New master password")?;
        self.ensure_security_operation_available()?;
        let ticket = self.operations.current();
        let kdf = self.default_kdf.clone();
        let (opened, contents) = self
            .operations
            .run_blocking(ticket, move || {
                let new_master_password = Zeroizing::new(new_master_password);
                let backup_json = Zeroizing::new(backup_json);
                let payload = validate_and_migrate_legacy_backup(&backup_json)?;
                let mut salt = vec![0u8; SALT_LEN];
                OsRng.fill_bytes(&mut salt);
                let key = Zeroizing::new(derive_key(&new_master_password, &salt, &kdf)?);
                let contents = encrypt_payload(&payload.json, &key, &salt, &kdf)?;
                Ok((
                    OpenedVault {
                        key,
                        salt,
                        kdf_params: kdf,
                        payload,
                    },
                    contents,
                ))
            })
            .await?;

        let payload = opened.payload.json.clone();
        let mut state = self.lock_state_for_result(ticket)?;
        persist_replacement(&self.path, &contents)?;
        install_key(&mut state, &opened);
        Ok(payload)
    }

    pub fn export(&self, payload: String) -> Result<String, String> {
        let payload = Zeroizing::new(payload);
        let payload = validate_and_normalize_payload(&payload)?;
        let state = self
            .state
            .lock()
            .map_err(|_| "Vault state is unavailable.")?;
        let (key, salt, kdf) = unlocked_material(&state, false)?;
        encrypt_payload(&payload.json, key, salt, kdf)
    }

    pub async fn change_master_password(
        &self,
        current_password: String,
        new_password: String,
        payload: String,
    ) -> Result<(), String> {
        validate_password(&new_password, "New master password")?;
        self.ensure_security_operation_available()?;
        let (ticket, current_key, current_salt, current_kdf) = {
            let state = self
                .state
                .lock()
                .map_err(|_| "Vault state is unavailable.")?;
            let (key, salt, kdf) = unlocked_material(&state, false)?;
            let mut key_copy = Zeroizing::new([0u8; KEY_LEN]);
            key_copy.copy_from_slice(key);
            (
                self.operations.current(),
                key_copy,
                salt.to_vec(),
                kdf.clone(),
            )
        };
        let new_kdf = self.default_kdf.clone();
        let (opened, contents) = self
            .operations
            .run_blocking(ticket, move || {
                let current_password = Zeroizing::new(current_password);
                let new_password = Zeroizing::new(new_password);
                let payload = Zeroizing::new(payload);
                let payload = validate_and_normalize_payload(&payload)?;
                let derived_current_key =
                    Zeroizing::new(derive_key(&current_password, &current_salt, &current_kdf)?);
                if !bool::from(derived_current_key.as_ref().ct_eq(current_key.as_ref())) {
                    return Err("Incorrect current master password.".into());
                }

                let mut new_salt = vec![0u8; SALT_LEN];
                OsRng.fill_bytes(&mut new_salt);
                let new_key = Zeroizing::new(derive_key(&new_password, &new_salt, &new_kdf)?);
                let contents = encrypt_payload(&payload.json, &new_key, &new_salt, &new_kdf)?;
                Ok((
                    OpenedVault {
                        key: new_key,
                        salt: new_salt,
                        kdf_params: new_kdf,
                        payload,
                    },
                    contents,
                ))
            })
            .await?;

        let mut state = self.lock_state_for_result(ticket)?;
        storage::replace_atomic(&self.path, contents.as_bytes())?;
        install_key(&mut state, &opened);
        Ok(())
    }

    fn ensure_security_operation_available(&self) -> Result<(), String> {
        let state = self
            .state
            .lock()
            .map_err(|_| "Vault state is unavailable.")?;
        if state.lifecycle_lock_reason.is_some() {
            Err("InvisPod is locking because the Mac session became inactive.".into())
        } else {
            Ok(())
        }
    }

    fn lock_state_for_result(
        &self,
        ticket: u64,
    ) -> Result<std::sync::MutexGuard<'_, VaultState>, String> {
        let state = self
            .state
            .lock()
            .map_err(|_| "Vault state is unavailable.")?;
        if !self.operations.is_current(ticket) || state.lifecycle_lock_reason.is_some() {
            return Err("Security operation cancelled. No result was applied.".into());
        }
        Ok(state)
    }
}

fn validate_password(password: &str, label: &str) -> Result<(), String> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(format!(
            "{label} must be at least {MIN_PASSWORD_LEN} characters."
        ));
    }
    Ok(())
}

fn unlocked_material(
    state: &VaultState,
    allow_during_lifecycle_lock: bool,
) -> Result<(&[u8; KEY_LEN], &[u8], &KdfParams), String> {
    if state.lifecycle_lock_reason.is_some() && !allow_during_lifecycle_lock {
        return Err("InvisPod is locking because the Mac session became inactive.".into());
    }
    let key = state.key.as_ref().ok_or("Vault is locked.")?;
    let salt = state.salt.as_deref().ok_or("Vault is locked.")?;
    let kdf = state.kdf_params.as_ref().ok_or("Vault is locked.")?;
    Ok((&key.0, salt, kdf))
}

fn install_key(state: &mut VaultState, opened: &OpenedVault) {
    let mut secret = SecretKey([0u8; KEY_LEN]);
    secret.0.copy_from_slice(opened.key.as_ref());
    state.key = Some(secret);
    state.salt = Some(opened.salt.clone());
    state.kdf_params = Some(opened.kdf_params.clone());
    state.lifecycle_lock_reason = None;
}

fn decrypt_and_validate(raw: &str, password: &str, source: &str) -> Result<OpenedVault, String> {
    let file = parse_vault_file(raw, source)?;
    let key = Zeroizing::new(derive_key(password, &file.salt, &file.kdf_params)?);
    let plaintext = decrypt(&key, &file.nonce, &file.ciphertext)?;
    let json = Zeroizing::new(
        String::from_utf8(plaintext.to_vec())
            .map_err(|_| format!("{source} payload is not valid UTF-8."))?,
    );
    let payload = validate_and_normalize_payload(&json)?;
    Ok(OpenedVault {
        key,
        salt: file.salt,
        kdf_params: file.kdf_params,
        payload,
    })
}

fn encrypt_payload(
    payload: &str,
    key: &[u8; KEY_LEN],
    salt: &[u8],
    kdf: &KdfParams,
) -> Result<String, String> {
    let (nonce, ciphertext) = encrypt(key, payload.as_bytes())?;
    build_vault_file(salt, &nonce, &ciphertext, kdf)
}

fn persist_replacement(path: &Path, contents: &str) -> Result<(), String> {
    if path.exists() {
        storage::replace_atomic(path, contents.as_bytes())
    } else {
        storage::create_new_atomic(path, contents.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const PASSWORD: &str = "correct horse battery staple";
    const NEW_PASSWORD: &str = "new battery horse staple";

    fn test_directory(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("invispod-service-{name}-{:016x}", OsRng.next_u64()))
    }

    fn test_kdf() -> KdfParams {
        KdfParams {
            m: 8 * 1024,
            t: 1,
            p: 1,
        }
    }

    fn payload(label: &str, password: &str, auto_lock_minutes: u16) -> String {
        serde_json::json!({
            "version": 3,
            "groups": [{
                "id": "g1",
                "name": "Email",
                "description": "",
                "createdAt": "2026-09-13T00:00:00Z"
            }],
            "items": [{
                "id": "i1",
                "name": label,
                "username": "me@example.com",
                "password": password,
                "category": "Email",
                "groupId": "g1",
                "createdAt": "2026-09-13T00:00:00Z",
                "updatedAt": "2026-09-13T00:00:00Z",
                "strength": 80,
                "status": "ok"
            }],
            "settings": {
                "defaultGeneratorLength": 22,
                "autoCopyGeneratedPasswords": false,
                "confirmBeforeDelete": true,
                "revealSelectedPasswordsByDefault": false,
                "showStrengthFeedback": true,
                "backupFilePrefix": "invispod-e2e",
                "autoLockMinutes": auto_lock_minutes
            }
        })
        .to_string()
    }

    fn legacy_plaintext_backup(label: &str, password: &str) -> String {
        serde_json::json!({
            "version": 1,
            "exportedAt": "2026-09-12T14:15:55.700Z",
            "settings": {
                "defaultGeneratorLength": 18,
                "autoCopyGeneratedPasswords": false,
                "confirmBeforeDelete": true,
                "revealSelectedPasswordsByDefault": false,
                "showStrengthFeedback": true,
                "backupFilePrefix": "keeper-backup"
            },
            "groups": [{
                "id": "g1",
                "name": "API Keys",
                "description": "",
                "createdAt": "2026-09-12T00:00:00Z"
            }],
            "items": [{
                "id": "i1",
                "name": label,
                "username": "device",
                "password": password,
                "category": "Gateway",
                "groupId": "g1",
                "createdAt": "2026-09-12T00:00:00Z",
                "updatedAt": "2026-09-12T00:00:00Z",
                "strength": 99,
                "status": "ok"
            }]
        })
        .to_string()
    }

    #[tokio::test]
    async fn full_lifecycle_and_clean_install_backup_round_trip() {
        let source_dir = test_directory("source");
        let source = VaultService::new_with_kdf(source_dir.clone(), test_kdf()).unwrap();
        let initial = payload("Primary", "  密码  ", 17);
        source.create(PASSWORD.into(), initial).await.unwrap();
        assert!(source.is_unlocked());

        let edited = payload("Edited", "  密码  ", 17);
        source.save(edited.clone()).unwrap();
        let backup = source.export(edited).unwrap();
        source.lock().unwrap();
        assert!(!source.is_unlocked());
        let unlocked = source.unlock(PASSWORD.into()).await.unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&unlocked).unwrap()["items"][0]["password"],
            "  密码  "
        );

        let clean_dir = test_directory("clean-install");
        let clean = VaultService::new_with_kdf(clean_dir.clone(), test_kdf()).unwrap();
        assert!(!clean.exists());
        let preview = clean
            .inspect_backup(PASSWORD.into(), backup.clone())
            .await
            .unwrap();
        assert_eq!((preview.group_count, preview.item_count), (1, 1));
        let restored = clean.restore(PASSWORD.into(), backup).await.unwrap();
        let restored: Value = serde_json::from_str(&restored).unwrap();
        assert_eq!(restored["items"][0]["name"], "Edited");
        assert_eq!(restored["settings"]["autoLockMinutes"], 17);
        clean.lock().unwrap();
        assert!(clean.unlock(PASSWORD.into()).await.is_ok());

        std::fs::remove_dir_all(source_dir).unwrap();
        std::fs::remove_dir_all(clean_dir).unwrap();
    }

    #[tokio::test]
    async fn version_4_vault_gains_custom_fields_that_survive_backup_and_restore() {
        let dir = test_directory("custom-fields-source");
        let service = VaultService::new_with_kdf(dir.clone(), test_kdf()).unwrap();
        let mut version_4: Value = serde_json::from_str(&payload("Mail", "secret", 11)).unwrap();
        version_4["version"] = 4.into();
        version_4["items"][0]["passwordRevision"] = 2.into();
        version_4["items"][0]["reviewedPasswordRevision"] = 1.into();
        service
            .create(PASSWORD.into(), version_4.to_string())
            .await
            .unwrap();
        service.lock().unwrap();

        let unlocked = service.unlock(PASSWORD.into()).await.unwrap();
        let mut current: Value = serde_json::from_str(&unlocked).unwrap();
        assert_eq!(current["version"], crate::schema::CURRENT_PAYLOAD_VERSION);
        assert_eq!(current["items"][0]["password"], "secret");
        assert_eq!(current["items"][0]["passwordRevision"], 2);
        assert_eq!(current["items"][0]["reviewedPasswordRevision"], 1);
        assert_eq!(current["items"][0]["customFields"], serde_json::json!([]));

        current["items"][0]["customFields"] =
            serde_json::json!([{ "id": "f1", "label": "Phone", "value": "+44 7700 900000" }]);
        service.save(current.to_string()).unwrap();
        let backup = service.export(current.to_string()).unwrap();
        service.lock().unwrap();
        let reopened = service.unlock(PASSWORD.into()).await.unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&reopened).unwrap()["items"][0]["customFields"][0]
                ["value"],
            "+44 7700 900000"
        );

        let clean_dir = test_directory("custom-fields-clean");
        let clean = VaultService::new_with_kdf(clean_dir.clone(), test_kdf()).unwrap();
        let restored = clean.restore(PASSWORD.into(), backup).await.unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&restored).unwrap()["items"][0]["customFields"][0]
                ["label"],
            "Phone"
        );

        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(clean_dir).unwrap();
    }

    #[tokio::test]
    async fn legacy_plaintext_import_encrypts_and_retains_the_previous_vault() {
        let dir = test_directory("legacy-plaintext-import");
        let service = VaultService::new_with_kdf(dir.clone(), test_kdf()).unwrap();
        service
            .create(PASSWORD.into(), payload("Existing", "old secret", 11))
            .await
            .unwrap();
        service.lock().unwrap();

        let legacy = legacy_plaintext_backup("Imported", " plaintext secret ");
        let preview = service.inspect_legacy_backup(legacy.clone()).await.unwrap();
        assert_eq!((preview.group_count, preview.item_count), (1, 1));
        let imported = service
            .restore_legacy_backup(NEW_PASSWORD.into(), legacy)
            .await
            .unwrap();
        let imported: Value = serde_json::from_str(&imported).unwrap();
        assert_eq!(imported["version"], crate::schema::CURRENT_PAYLOAD_VERSION);
        assert_eq!(imported["settings"]["autoLockMinutes"], 5);
        assert_eq!(imported["items"][0]["password"], " plaintext secret ");
        assert!(dir.join("vault.previous.json").exists());

        let previous = std::fs::read_to_string(dir.join("vault.previous.json")).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(
                &decrypt_and_validate(&previous, PASSWORD, "Previous vault")
                    .unwrap()
                    .payload
                    .json
            )
            .unwrap()["items"][0]["name"],
            "Existing"
        );

        service.lock().unwrap();
        assert!(service.unlock(PASSWORD.into()).await.is_err());
        let reopened = service.unlock(NEW_PASSWORD.into()).await.unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&reopened).unwrap()["items"][0]["name"],
            "Imported"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn password_rotation_uses_current_payload_and_invalidates_old_password() {
        let dir = test_directory("rotation");
        let service = VaultService::new_with_kdf(dir.clone(), test_kdf()).unwrap();
        service
            .create(PASSWORD.into(), payload("Before", "secret", 5))
            .await
            .unwrap();
        let current = payload("During rotation", " secret with spaces ", 9);
        service
            .change_master_password(PASSWORD.into(), NEW_PASSWORD.into(), current)
            .await
            .unwrap();
        service.lock().unwrap();
        assert!(service.unlock(PASSWORD.into()).await.is_err());
        let unlocked = service.unlock(NEW_PASSWORD.into()).await.unwrap();
        let unlocked: Value = serde_json::from_str(&unlocked).unwrap();
        assert_eq!(unlocked["items"][0]["name"], "During rotation");
        assert_eq!(unlocked["items"][0]["password"], " secret with spaces ");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn lifecycle_lock_blocks_secret_commands_but_allows_final_save() {
        let dir = test_directory("native-lock");
        let service = VaultService::new_with_kdf(dir.clone(), test_kdf()).unwrap();
        let initial = payload("Before", "secret", 5);
        service.create(PASSWORD.into(), initial).await.unwrap();
        assert!(service.request_lifecycle_lock("Mac session locked".into()));
        assert!(!service.is_unlocked());
        assert!(service.export(payload("Blocked", "secret", 5)).is_err());
        service.save(payload("Final save", "secret", 5)).unwrap();
        service.lock().unwrap();
        let unlocked = service.unlock(PASSWORD.into()).await.unwrap();
        assert!(unlocked.contains("Final save"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
