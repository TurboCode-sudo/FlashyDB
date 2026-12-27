use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use argon2::Argon2;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

/// Custom cross-platform encrypted container magic header ("FDBVLT01").
const MAGIC: &[u8; 8] = b"FDBVLT01";
const VERSION: u8 = 1;
const FLAG_KEYFILE: u8 = 0;
const FLAG_MASTER_PASSWORD: u8 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const HEADER_LEN: usize = 8 + 1 + 1 + SALT_LEN + NONCE_LEN; // 50 bytes

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct VaultPayload {
    passwords: HashMap<Uuid, String>,
}

/// Manages FlashyDB's `.vault` encrypted password container.
/// Uses Argon2id KDF + XChaCha20-Poly1305 AEAD with the header bound as AAD.
pub struct Vault {
    vault_path: PathBuf,
    keyfile_path: PathBuf,
    has_master_password: bool,
    key: Option<Zeroizing<[u8; 32]>>,
    pub passwords: HashMap<Uuid, String>,
}

impl Vault {
    pub fn new(config_dir: &Path) -> Self {
        let vault_path = config_dir.join("flashydb.vault");
        let keyfile_path = config_dir.join("flashydb.key");
        let has_master_password = Self::detect_master_password(&vault_path);
        Self {
            vault_path,
            keyfile_path,
            has_master_password,
            key: None,
            passwords: HashMap::new(),
        }
    }

    pub fn is_locked(&self) -> bool {
        self.key.is_none()
    }

    pub fn has_master_password(&self) -> bool {
        self.has_master_password
    }

    pub fn auto_unlock_if_possible(&mut self) -> Result<bool, String> {
        if self.has_master_password {
            return Ok(false);
        }
        let key = self.load_or_create_keyfile()?;
        if self.vault_path.exists() {
            let data = fs::read(&self.vault_path).map_err(|e| format!("Vault read error: {e}"))?;
            let decoded = decrypt_container(&data, Some(&key), None, FLAG_KEYFILE)?;
            self.passwords = decoded.passwords;
        }
        self.key = Some(key);
        Ok(true)
    }

    pub fn unlock_with_password(&mut self, password: &str) -> Result<(), String> {
        if !self.vault_path.exists() {
            let mut salt = [0u8; SALT_LEN];
            rand::rngs::OsRng.fill_bytes(&mut salt);
            let key = derive_key_argon2(password, &salt)?;
            self.key = Some(key);
            self.has_master_password = true;
            return self.save_with_salt(salt, FLAG_MASTER_PASSWORD);
        }
        let data = fs::read(&self.vault_path).map_err(|e| format!("Vault read error: {e}"))?;
        if data.len() < HEADER_LEN {
            return Err("Vault file is corrupted or truncated.".into());
        }
        let salt: [u8; SALT_LEN] = data[10..10 + SALT_LEN].try_into().unwrap();
        let key = derive_key_argon2(password, &salt)?;
        let decoded = decrypt_container(&data, Some(&key), None, FLAG_MASTER_PASSWORD)
            .map_err(|_| "Incorrect master password or corrupted vault.".to_string())?;
        self.passwords = decoded.passwords;
        self.key = Some(key);
        self.has_master_password = true;
        Ok(())
    }

    pub fn set_master_password(&mut self, new_password: Option<&str>) -> Result<(), String> {
        match new_password {
            Some(pw) if !pw.is_empty() => {
                let mut salt = [0u8; SALT_LEN];
                rand::rngs::OsRng.fill_bytes(&mut salt);
                let key = derive_key_argon2(pw, &salt)?;
                self.key = Some(key);
                self.has_master_password = true;
                self.save_with_salt(salt, FLAG_MASTER_PASSWORD)?;
                // Remove keyfile when switching to master password
                if self.keyfile_path.exists() {
                    let _ = fs::remove_file(&self.keyfile_path);
                }
                Ok(())
            }
            _ => {
                let key = self.load_or_create_keyfile()?;
                self.key = Some(key);
                self.has_master_password = false;
                let salt = [0u8; SALT_LEN];
                self.save_with_salt(salt, FLAG_KEYFILE)
            }
        }
    }

    pub fn set_password(&mut self, conn_id: Uuid, password: String) -> Result<(), String> {
        self.passwords.insert(conn_id, password);
        self.save()
    }

    pub fn remove_password(&mut self, conn_id: &Uuid) -> Result<(), String> {
        self.passwords.remove(conn_id);
        self.save()
    }

    pub fn save(&mut self) -> Result<(), String> {
        if self.key.is_none() {
            return Err("Vault is locked.".into());
        }
        let mut salt = [0u8; SALT_LEN];
        let flag = if self.has_master_password {
            // Reuse existing salt so master password stays valid without prompting again
            if let Ok(existing) = fs::read(&self.vault_path)
                && existing.len() >= HEADER_LEN
                && existing[9] == FLAG_MASTER_PASSWORD
            {
                salt.copy_from_slice(&existing[10..10 + SALT_LEN]);
            } else {
                rand::rngs::OsRng.fill_bytes(&mut salt);
            }
            FLAG_MASTER_PASSWORD
        } else {
            FLAG_KEYFILE
        };
        self.save_with_salt(salt, flag)
    }

    fn save_with_salt(&self, salt: [u8; SALT_LEN], flag: u8) -> Result<(), String> {
        let key = self.key.as_ref().ok_or("Vault is locked.")?;
        let payload = VaultPayload {
            passwords: self.passwords.clone(),
        };
        let bytes = encrypt_container(&payload, key, salt, flag)?;
        write_secret_file_atomic(&self.vault_path, &bytes)
            .map_err(|e| format!("Vault write error: {e}"))
    }

    fn load_or_create_keyfile(&self) -> Result<Zeroizing<[u8; 32]>, String> {
        if self.keyfile_path.exists() {
            let mut raw = fs::read(&self.keyfile_path)
                .map_err(|e| format!("Keyfile read error: {e}"))?;
            if raw.len() == 32 {
                let mut key = Zeroizing::new([0u8; 32]);
                key.copy_from_slice(&raw);
                raw.zeroize();
                return Ok(key);
            }
            raw.zeroize();
            return Err("Keyfile is corrupted or invalid length (expected 32 bytes). Refusing to overwrite.".into());
        }
        let mut key = Zeroizing::new([0u8; 32]);
        rand::rngs::OsRng.fill_bytes(key.as_mut());
        write_secret_file_atomic(&self.keyfile_path, key.as_ref())
            .map_err(|e| format!("Keyfile write error: {e}"))?;
        Ok(key)
    }

    fn detect_master_password(path: &Path) -> bool {
        fs::read(path)
            .ok()
            .filter(|b| b.len() >= HEADER_LEN && &b[0..8] == MAGIC && b[8] == VERSION)
            .map(|b| b[9] == FLAG_MASTER_PASSWORD)
            .unwrap_or(false)
    }
}

fn derive_key_argon2(password: &str, salt: &[u8; SALT_LEN]) -> Result<Zeroizing<[u8; 32]>, String> {
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, out.as_mut())
        .map_err(|e| format!("Argon2id derivation error: {e}"))?;
    Ok(out)
}

fn encrypt_container(
    payload: &VaultPayload,
    key: &[u8; 32],
    salt: [u8; SALT_LEN],
    flag: u8,
) -> Result<Vec<u8>, String> {
    let mut plaintext = Zeroizing::new(
        serde_json::to_vec(payload).map_err(|e| format!("Vault serialize error: {e}"))?,
    );
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);

    let mut header = Vec::with_capacity(HEADER_LEN);
    header.extend_from_slice(MAGIC);
    header.push(VERSION);
    header.push(flag);
    header.extend_from_slice(&salt);
    header.extend_from_slice(&nonce_bytes);

    let cipher = XChaCha20Poly1305::new(key.into());
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload {
                msg: plaintext.as_ref(),
                aad: &header,
            },
        )
        .map_err(|e| format!("Vault encrypt error: {e}"))?;

    plaintext.zeroize();
    let mut out = Vec::with_capacity(header.len() + ciphertext.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

fn decrypt_container(
    data: &[u8],
    key: Option<&[u8; 32]>,
    password: Option<&str>,
    expected_flag: u8,
) -> Result<VaultPayload, String> {
    if data.len() < HEADER_LEN {
        return Err("Vault too short.".into());
    }
    if &data[0..8] != MAGIC {
        return Err("Invalid vault magic.".into());
    }
    if data[8] != VERSION {
        return Err("Unsupported vault version.".into());
    }
    if data[9] != expected_flag {
        return Err("Vault unlock mode mismatch.".into());
    }
    let header = &data[0..HEADER_LEN];
    let salt: [u8; SALT_LEN] = data[10..10 + SALT_LEN].try_into().unwrap();
    let nonce_bytes: [u8; NONCE_LEN] = data[10 + SALT_LEN..HEADER_LEN].try_into().unwrap();
    let ciphertext = &data[HEADER_LEN..];

    let derived;
    let raw_key: &[u8; 32] = match (key, password) {
        (Some(k), _) => k,
        (None, Some(pw)) => {
            derived = derive_key_argon2(pw, &salt)?;
            &*derived
        }
        (None, None) => return Err("Missing decryption key.".into()),
    };

    let cipher = XChaCha20Poly1305::new(raw_key.into());
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(&nonce_bytes),
                Payload {
                    msg: ciphertext,
                    aad: header,
                },
            )
            .map_err(|_| "Authentication failed.".to_string())?,
    );
    serde_json::from_slice(plaintext.as_ref())
        .map_err(|e| format!("Vault deserialize error: {e}"))
}

/// Writes sensitive data atomically via a sibling temp file (0o600 on Unix).
pub fn write_secret_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Create config dir failed: {e}"))?;
    }
    let tmp_name = format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("flashydb"),
        Uuid::new_v4()
    );
    let tmp_path = path.with_file_name(tmp_name);
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts
        .open(&tmp_path)
        .map_err(|e| format!("Temp file create error: {e}"))?;
    if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Temp file write error: {e}"));
    }
    drop(file);
    #[cfg(unix)]
    restrict_file_permissions(&tmp_path)?;
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Atomic rename error: {e}"));
    }
    Ok(())
}

#[cfg(unix)]
fn restrict_file_permissions(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let meta = fs::metadata(path).map_err(|e| format!("Metadata error: {e}"))?;
    let mut perms = meta.permissions();
    perms.set_mode(0o600);
    fs::set_permissions(path, perms).map_err(|e| format!("Set permissions 0600 error: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_roundtrip_argon2_xchacha20poly1305() {
        let mut payload = VaultPayload::default();
        let id = Uuid::new_v4();
        payload.passwords.insert(id, "s3cr3t!pass".into());

        let salt = [7u8; SALT_LEN];
        let key = derive_key_argon2("master-pass", &salt).unwrap();
        let enc = encrypt_container(&payload, &key, salt, FLAG_MASTER_PASSWORD).unwrap();

        let dec = decrypt_container(&enc, None, Some("master-pass"), FLAG_MASTER_PASSWORD).unwrap();
        assert_eq!(dec.passwords.get(&id).map(String::as_str), Some("s3cr3t!pass"));

        assert!(decrypt_container(&enc, None, Some("wrong-pass"), FLAG_MASTER_PASSWORD).is_err());
        assert!(decrypt_container(&enc, None, Some("master-pass"), FLAG_KEYFILE).is_err());

        // Tampering with header (AAD) must fail authentication
        let mut tampered = enc.clone();
        tampered[9] ^= 1;
        assert!(decrypt_container(&tampered, None, Some("master-pass"), FLAG_MASTER_PASSWORD).is_err());
    }

    #[test]
    fn corrupted_keyfile_is_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("flashydb_vault_test_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let key_path = dir.join("flashydb.key");
        fs::write(&key_path, b"corrupt-short-key").unwrap();

        let vault = Vault::new(&dir);
        assert!(vault.load_or_create_keyfile().is_err());
        assert_eq!(fs::read(&key_path).unwrap(), b"corrupt-short-key");

        let _ = fs::remove_dir_all(&dir);
    }
}
