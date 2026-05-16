#![cfg_attr(
  all(not(debug_assertions), target_os = "windows"),
  windows_subsystem = "windows"
)]

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use aes_gcm::{
  aead::{Aead, KeyInit, OsRng},
  Aes256Gcm, Key, Nonce,
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use zeroize::{Zeroize, ZeroizeOnDrop};

const KDF_MEM_KIB: u32 = 64 * 1024;
const KDF_T_COST: u32 = 3;
const KDF_P_COST: u32 = 4;
const KEY_LEN: usize = 32;
const SALT_LEN: usize = 32;
const NONCE_LEN: usize = 12;
const VAULT_VERSION: u32 = 2;
const MIN_PASSWORD_LEN: usize = 8;

#[derive(Serialize, Deserialize, Clone)]
struct KdfParams {
  m: u32,
  t: u32,
  p: u32,
}

#[derive(Serialize, Deserialize)]
struct VaultFile {
  version: u32,
  kdf: String,
  kdf_params: KdfParams,
  salt: String,
  nonce: String,
  ciphertext: String,
}

#[derive(ZeroizeOnDrop)]
struct SecretKey([u8; KEY_LEN]);

#[derive(Default)]
struct VaultState {
  key: Option<SecretKey>,
  salt: Option<Vec<u8>>,
  kdf_params: Option<KdfParams>,
}

fn vault_path(app: &AppHandle) -> Result<PathBuf, String> {
  let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
  fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
  Ok(dir.join("vault.json"))
}

fn derive_key(password: &str, salt: &[u8], params: &KdfParams) -> Result<[u8; KEY_LEN], String> {
  let argon_params = Params::new(params.m, params.t, params.p, Some(KEY_LEN))
    .map_err(|e| format!("Invalid KDF parameters: {e}"))?;
  let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
  let mut key = [0u8; KEY_LEN];
  argon
    .hash_password_into(password.as_bytes(), salt, &mut key)
    .map_err(|e| format!("Key derivation failed: {e}"))?;
  Ok(key)
}

fn cipher_from(key: &[u8; KEY_LEN]) -> Aes256Gcm {
  let gk = Key::<Aes256Gcm>::from_slice(key);
  Aes256Gcm::new(gk)
}

fn encrypt(key: &[u8; KEY_LEN], plaintext: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
  let cipher = cipher_from(key);
  let mut nonce_bytes = [0u8; NONCE_LEN];
  OsRng.fill_bytes(&mut nonce_bytes);
  let nonce = Nonce::from_slice(&nonce_bytes);
  let ct = cipher
    .encrypt(nonce, plaintext)
    .map_err(|_| "Encryption failed.".to_string())?;
  Ok((nonce_bytes.to_vec(), ct))
}

fn decrypt(key: &[u8; KEY_LEN], nonce_bytes: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, String> {
  if nonce_bytes.len() != NONCE_LEN {
    return Err("Invalid nonce length in vault file.".to_string());
  }
  let cipher = cipher_from(key);
  let nonce = Nonce::from_slice(nonce_bytes);
  cipher
    .decrypt(nonce, ciphertext)
    .map_err(|_| "Decryption failed. The master password may be incorrect, or the vault file may be corrupted.".to_string())
}

fn store_key(state: &State<'_, Mutex<VaultState>>, key_bytes: &mut [u8; KEY_LEN], salt: Vec<u8>, kdf: KdfParams) {
  let mut st = state.lock().expect("vault state poisoned");
  let mut secret = SecretKey([0u8; KEY_LEN]);
  secret.0.copy_from_slice(key_bytes);
  st.key = Some(secret);
  st.salt = Some(salt);
  st.kdf_params = Some(kdf);
  key_bytes.zeroize();
}

fn build_file(salt: &[u8], nonce: &[u8], ciphertext: &[u8], kdf: &KdfParams) -> VaultFile {
  VaultFile {
    version: VAULT_VERSION,
    kdf: "argon2id".into(),
    kdf_params: kdf.clone(),
    salt: B64.encode(salt),
    nonce: B64.encode(nonce),
    ciphertext: B64.encode(ciphertext),
  }
}

#[tauri::command]
fn vault_exists(app: AppHandle) -> Result<bool, String> {
  Ok(vault_path(&app)?.exists())
}

#[tauri::command]
fn is_unlocked(state: State<'_, Mutex<VaultState>>) -> bool {
  state.lock().map(|s| s.key.is_some()).unwrap_or(false)
}

#[tauri::command]
fn create_vault(
  app: AppHandle,
  state: State<'_, Mutex<VaultState>>,
  master_password: String,
  initial_payload: String,
) -> Result<(), String> {
  if master_password.chars().count() < MIN_PASSWORD_LEN {
    return Err(format!("Master password must be at least {MIN_PASSWORD_LEN} characters."));
  }
  let path = vault_path(&app)?;
  if path.exists() {
    return Err("A vault already exists on this machine.".into());
  }
  let kdf = KdfParams { m: KDF_MEM_KIB, t: KDF_T_COST, p: KDF_P_COST };
  let mut salt = vec![0u8; SALT_LEN];
  OsRng.fill_bytes(&mut salt);
  let mut key = derive_key(&master_password, &salt, &kdf)?;
  let (nonce, ciphertext) = encrypt(&key, initial_payload.as_bytes())?;
  let file = build_file(&salt, &nonce, &ciphertext, &kdf);
  fs::write(
    &path,
    serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?,
  )
  .map_err(|e| format!("Could not write vault file: {e}"))?;
  store_key(&state, &mut key, salt, kdf);
  Ok(())
}

#[tauri::command]
fn unlock_vault(
  app: AppHandle,
  state: State<'_, Mutex<VaultState>>,
  master_password: String,
) -> Result<String, String> {
  let path = vault_path(&app)?;
  let raw = fs::read_to_string(&path).map_err(|e| format!("Could not read vault file: {e}"))?;
  let file: VaultFile = serde_json::from_str(&raw).map_err(|e| format!("Vault file is corrupted: {e}"))?;
  if file.kdf != "argon2id" {
    return Err(format!("Unsupported KDF '{}' in vault file.", file.kdf));
  }
  let salt = B64.decode(&file.salt).map_err(|e| e.to_string())?;
  let nonce = B64.decode(&file.nonce).map_err(|e| e.to_string())?;
  let ct = B64.decode(&file.ciphertext).map_err(|e| e.to_string())?;
  let mut key = derive_key(&master_password, &salt, &file.kdf_params)?;
  let plaintext = match decrypt(&key, &nonce, &ct) {
    Ok(pt) => pt,
    Err(e) => {
      key.zeroize();
      return Err(e);
    }
  };
  let json = String::from_utf8(plaintext).map_err(|e| e.to_string())?;
  store_key(&state, &mut key, salt, file.kdf_params);
  Ok(json)
}

#[tauri::command]
fn save_vault(
  app: AppHandle,
  state: State<'_, Mutex<VaultState>>,
  payload: String,
) -> Result<(), String> {
  let st = state.lock().map_err(|_| "vault state poisoned")?;
  let key = st.key.as_ref().ok_or("Vault is locked.")?;
  let salt = st.salt.as_ref().ok_or("Vault is locked.")?;
  let kdf = st.kdf_params.as_ref().ok_or("Vault is locked.")?;
  let (nonce, ciphertext) = encrypt(&key.0, payload.as_bytes())?;
  let file = build_file(salt, &nonce, &ciphertext, kdf);
  let path = vault_path(&app)?;
  fs::write(
    &path,
    serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?,
  )
  .map_err(|e| format!("Could not write vault file: {e}"))?;
  Ok(())
}

#[tauri::command]
fn lock_vault(state: State<'_, Mutex<VaultState>>) {
  if let Ok(mut st) = state.lock() {
    st.key = None;
    st.salt = None;
    st.kdf_params = None;
  }
}

#[tauri::command]
fn restore_backup(
  app: AppHandle,
  state: State<'_, Mutex<VaultState>>,
  master_password: String,
  backup_json: String,
) -> Result<String, String> {
  let file: VaultFile = serde_json::from_str(&backup_json)
    .map_err(|e| format!("Backup file is not valid: {e}"))?;
  if file.kdf != "argon2id" {
    return Err(format!("Unsupported KDF '{}' in backup.", file.kdf));
  }
  let salt = B64.decode(&file.salt).map_err(|e| e.to_string())?;
  let nonce = B64.decode(&file.nonce).map_err(|e| e.to_string())?;
  let ct = B64.decode(&file.ciphertext).map_err(|e| e.to_string())?;
  let mut key = derive_key(&master_password, &salt, &file.kdf_params)?;
  let plaintext = match decrypt(&key, &nonce, &ct) {
    Ok(pt) => pt,
    Err(e) => {
      key.zeroize();
      return Err(e);
    }
  };
  let json = String::from_utf8(plaintext).map_err(|e| e.to_string())?;
  let path = vault_path(&app)?;
  fs::write(&path, &backup_json).map_err(|e| format!("Could not write vault file: {e}"))?;
  store_key(&state, &mut key, salt, file.kdf_params);
  Ok(json)
}

#[tauri::command]
fn export_backup(
  state: State<'_, Mutex<VaultState>>,
  payload: String,
) -> Result<String, String> {
  let st = state.lock().map_err(|_| "vault state poisoned")?;
  let key = st.key.as_ref().ok_or("Vault is locked.")?;
  let salt = st.salt.as_ref().ok_or("Vault is locked.")?;
  let kdf = st.kdf_params.as_ref().ok_or("Vault is locked.")?;
  let (nonce, ciphertext) = encrypt(&key.0, payload.as_bytes())?;
  let file = build_file(salt, &nonce, &ciphertext, kdf);
  serde_json::to_string_pretty(&file).map_err(|e| e.to_string())
}

fn main() {
  tauri::Builder::default()
    .manage(Mutex::new(VaultState::default()))
    .invoke_handler(tauri::generate_handler![
      vault_exists,
      is_unlocked,
      create_vault,
      unlock_vault,
      save_vault,
      lock_vault,
      export_backup,
      restore_backup,
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
