"""Test copied, unchanged crypto helpers with synthetic data in a temporary crate.

Run from the project root: python3 docs/review-evidence/backend-probes.py
This does not run Tauri commands or access the user's vault.
"""
import os
from pathlib import Path
import subprocess
import tempfile

root = Path.cwd()
source = (root / 'src-tauri/src/main.rs').read_text()
helpers = source[source.index('fn derive_key('):source.index('fn store_key(')]
types = source[source.index('const KDF_MEM_KIB'):source.index('#[derive(ZeroizeOnDrop)]')]
imports = '''use aes_gcm::{aead::{Aead, KeyInit, OsRng}, Aes256Gcm, Key, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::RngCore;
use serde::{Deserialize, Serialize};
'''
tests = r'''
#[test]
fn production_crypto_roundtrip_and_rejection() {
  let p = KdfParams { m: KDF_MEM_KIB, t: KDF_T_COST, p: KDF_P_COST };
  let key = derive_key("synthetic review passphrase", &[42u8; SALT_LEN], &p).unwrap();
  let (nonce, ct) = encrypt(&key, b"synthetic vault data").unwrap();
  assert_eq!(decrypt(&key, &nonce, &ct).unwrap(), b"synthetic vault data");
  let mut wrong_key = key; wrong_key[0] ^= 1;
  assert!(decrypt(&wrong_key, &nonce, &ct).is_err());
  let mut tampered = ct.clone(); tampered[0] ^= 1;
  assert!(decrypt(&key, &nonce, &tampered).is_err());
  assert!(decrypt(&key, &[0; 11], &ct).is_err());
}

#[test]
fn library_accepts_resource_costs_that_app_does_not_bound() {
  // Validate only: DO NOT allocate this memory or perform this many iterations.
  assert!(Params::new(4 * 1024 * 1024, 3, 4, Some(KEY_LEN)).is_ok());
  assert!(Params::new(64 * 1024, 1_000_000, 4, Some(KEY_LEN)).is_ok());
}

#[test]
fn_container_version_is_only_deserialized() {}
'''.replace('fn_container_version_is_only_deserialized() {}', '''fn container_version_is_only_deserialized() {
  let raw = r#"{"version":999,"kdf":"argon2id","kdf_params":{"m":65536,"t":3,"p":4},"salt":"","nonce":"","ciphertext":""}"#;
  let v: VaultFile = serde_json::from_str(raw).unwrap();
  assert_eq!(v.version, 999);
}''')

with tempfile.TemporaryDirectory(prefix='keeper-backend-review-') as temporary:
    p = Path(temporary)
    (p / 'src').mkdir()
    (p / 'src/lib.rs').write_text(imports + types + helpers + tests)
    (p / 'Cargo.toml').write_text('''[package]
name = "keeper-review-crypto"
version = "0.0.0"
edition = "2021"
[dependencies]
aes-gcm = "=0.10.3"
argon2 = "=0.5.3"
rand = "=0.8.5"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
''')
    env = dict(os.environ)
    env.update(RUSTUP_HOME=str(root / '.rustup'), CARGO_HOME=str(root / '.cargo'),
               CARGO_TARGET_DIR=str(root / 'src-tauri/target'))
    subprocess.run([str(root / '.cargo/bin/cargo'), 'test', '--offline', '--manifest-path', str(p / 'Cargo.toml')],
                   env=env, check=True)
