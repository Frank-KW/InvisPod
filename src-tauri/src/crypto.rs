use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::schema::MAX_PAYLOAD_BYTES;

pub const KDF_MEM_KIB: u32 = 64 * 1024;
pub const KDF_T_COST: u32 = 3;
pub const KDF_P_COST: u32 = 4;
pub const KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 32;
const NONCE_LEN: usize = 12;
const AUTH_TAG_LEN: usize = 16;
const VAULT_VERSION: u32 = 2;
pub const MAX_CONTAINER_BYTES: usize = 16 * 1024 * 1024;
const MIN_KDF_MEM_KIB: u32 = 8 * 1024;
const MAX_KDF_MEM_KIB: u32 = 256 * 1024;
const MIN_KDF_T_COST: u32 = 1;
const MAX_KDF_T_COST: u32 = 10;
const MIN_KDF_P_COST: u32 = 1;
const MAX_KDF_P_COST: u32 = 8;

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct KdfParams {
    pub m: u32,
    pub t: u32,
    pub p: u32,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VaultFile {
    version: u32,
    kdf: String,
    kdf_params: KdfParams,
    salt: String,
    nonce: String,
    ciphertext: String,
}

#[derive(Debug)]
pub struct DecodedVaultFile {
    pub kdf_params: KdfParams,
    pub salt: Vec<u8>,
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

pub fn standard_kdf() -> KdfParams {
    KdfParams {
        m: KDF_MEM_KIB,
        t: KDF_T_COST,
        p: KDF_P_COST,
    }
}

pub fn validate_kdf(params: &KdfParams) -> Result<(), String> {
    if !(MIN_KDF_MEM_KIB..=MAX_KDF_MEM_KIB).contains(&params.m)
        || !(MIN_KDF_T_COST..=MAX_KDF_T_COST).contains(&params.t)
        || !(MIN_KDF_P_COST..=MAX_KDF_P_COST).contains(&params.p)
    {
        return Err("Vault KDF parameters are outside InvisPod's supported safety limits.".into());
    }
    Ok(())
}

pub fn derive_key(
    password: &str,
    salt: &[u8],
    params: &KdfParams,
) -> Result<[u8; KEY_LEN], String> {
    validate_kdf(params)?;
    if salt.len() != SALT_LEN {
        return Err("Invalid salt length in vault file.".into());
    }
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
    let generic_key = Key::<Aes256Gcm>::from_slice(key);
    Aes256Gcm::new(generic_key)
}

pub fn encrypt(key: &[u8; KEY_LEN], plaintext: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
    if plaintext.len() > MAX_PAYLOAD_BYTES {
        return Err("Vault payload is too large.".into());
    }
    let cipher = cipher_from(key);
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| "Encryption failed.".to_string())?;
    Ok((nonce_bytes.to_vec(), ciphertext))
}

pub fn decrypt(
    key: &[u8; KEY_LEN],
    nonce_bytes: &[u8],
    ciphertext: &[u8],
) -> Result<Zeroizing<Vec<u8>>, String> {
    if nonce_bytes.len() != NONCE_LEN {
        return Err("Invalid nonce length in vault file.".into());
    }
    if !(AUTH_TAG_LEN..=MAX_PAYLOAD_BYTES + AUTH_TAG_LEN).contains(&ciphertext.len()) {
        return Err("Invalid ciphertext size in vault file.".into());
    }
    let cipher = cipher_from(key);
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher
    .decrypt(nonce, ciphertext)
    .map(Zeroizing::new)
    .map_err(|_| {
      "Decryption failed. The master password may be incorrect, or the vault file may be corrupted."
        .to_string()
    })
}

fn max_base64_len(decoded_len: usize) -> usize {
    decoded_len.div_ceil(3) * 4
}

pub fn parse_vault_file(raw: &str, source: &str) -> Result<DecodedVaultFile, String> {
    if raw.len() > MAX_CONTAINER_BYTES {
        return Err(format!("{source} is too large."));
    }
    let file: VaultFile =
        serde_json::from_str(raw).map_err(|e| format!("{source} is not valid: {e}"))?;
    if file.version != VAULT_VERSION {
        return Err(format!(
            "Unsupported vault container version {}.",
            file.version
        ));
    }
    if file.kdf != "argon2id" {
        return Err(format!("Unsupported KDF '{}' in {source}.", file.kdf));
    }
    validate_kdf(&file.kdf_params)?;

    if file.salt.len() > max_base64_len(SALT_LEN)
        || file.nonce.len() > max_base64_len(NONCE_LEN)
        || file.ciphertext.len() > max_base64_len(MAX_PAYLOAD_BYTES + AUTH_TAG_LEN)
    {
        return Err(format!("{source} contains an oversized encoded field."));
    }

    let salt = B64
        .decode(&file.salt)
        .map_err(|_| format!("{source} contains an invalid salt."))?;
    let nonce = B64
        .decode(&file.nonce)
        .map_err(|_| format!("{source} contains an invalid nonce."))?;
    let ciphertext = B64
        .decode(&file.ciphertext)
        .map_err(|_| format!("{source} contains invalid ciphertext."))?;

    if salt.len() != SALT_LEN || nonce.len() != NONCE_LEN {
        return Err(format!(
            "{source} contains invalid cryptographic field lengths."
        ));
    }
    if !(AUTH_TAG_LEN..=MAX_PAYLOAD_BYTES + AUTH_TAG_LEN).contains(&ciphertext.len()) {
        return Err(format!("{source} contains an invalid ciphertext size."));
    }

    Ok(DecodedVaultFile {
        kdf_params: file.kdf_params,
        salt,
        nonce,
        ciphertext,
    })
}

pub fn build_vault_file(
    salt: &[u8],
    nonce: &[u8],
    ciphertext: &[u8],
    kdf: &KdfParams,
) -> Result<String, String> {
    validate_kdf(kdf)?;
    if salt.len() != SALT_LEN || nonce.len() != NONCE_LEN {
        return Err("Cannot build a vault with invalid cryptographic field lengths.".into());
    }
    let file = VaultFile {
        version: VAULT_VERSION,
        kdf: "argon2id".into(),
        kdf_params: kdf.clone(),
        salt: B64.encode(salt),
        nonce: B64.encode(nonce),
        ciphertext: B64.encode(ciphertext),
    };
    serde_json::to_string_pretty(&file).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroize::Zeroize;

    #[test]
    fn encryption_round_trip_and_tamper_rejection() {
        let params = standard_kdf();
        let salt = [7u8; SALT_LEN];
        let mut key = derive_key("correct horse battery staple", &salt, &params).unwrap();
        let (nonce, mut ciphertext) = encrypt(&key, br#"{"version":3}"#).unwrap();
        assert_eq!(
            &*decrypt(&key, &nonce, &ciphertext).unwrap(),
            br#"{"version":3}"#
        );
        ciphertext[0] ^= 1;
        assert!(decrypt(&key, &nonce, &ciphertext).is_err());
        key.zeroize();
    }

    #[test]
    fn rejects_excessive_kdf_before_derivation() {
        let file = VaultFile {
            version: VAULT_VERSION,
            kdf: "argon2id".into(),
            kdf_params: KdfParams {
                m: 4 * 1024 * 1024,
                t: 3,
                p: 4,
            },
            salt: B64.encode([0u8; SALT_LEN]),
            nonce: B64.encode([0u8; NONCE_LEN]),
            ciphertext: B64.encode([0u8; AUTH_TAG_LEN]),
        };
        let raw = serde_json::to_string(&file).unwrap();
        assert!(parse_vault_file(&raw, "Backup file")
            .unwrap_err()
            .contains("safety limits"));
    }

    #[test]
    fn rejects_unsupported_container_versions() {
        let file = VaultFile {
            version: 99,
            kdf: "argon2id".into(),
            kdf_params: standard_kdf(),
            salt: B64.encode([0u8; SALT_LEN]),
            nonce: B64.encode([0u8; NONCE_LEN]),
            ciphertext: B64.encode([0u8; AUTH_TAG_LEN]),
        };
        let raw = serde_json::to_string(&file).unwrap();
        assert!(parse_vault_file(&raw, "Vault file")
            .unwrap_err()
            .contains("Unsupported vault container version"));
    }
}
