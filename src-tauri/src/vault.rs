use anyhow::{anyhow, bail, Context};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use rand::{Rng, RngCore};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use zeroize::{Zeroize, Zeroizing};

use crate::model::{atomic_write, now_ms, random_hex};

const MAGIC: &[u8; 8] = b"PBLTV001";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const KEY_LEN: usize = 32;
const HEADER_LEN: usize = 8 + SALT_LEN + NONCE_LEN + 4 + 4 + 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultEntry {
    pub id: String,
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub created: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VaultEntryView {
    pub id: String,
    pub title: String,
    pub username: String,
    pub url: String,
    pub notes: String,
    pub created: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VaultStatus {
    pub exists: bool,
    pub unlocked: bool,
    pub count: usize,
    pub autolock_minutes: u64,
    pub last_activity_ms: u64,
}

#[derive(Debug, Clone, Copy)]
struct Header {
    salt: [u8; SALT_LEN],
    nonce: [u8; NONCE_LEN],
    m_cost: u32,
    t_cost: u32,
    p_cost: u32,
}

pub struct Vault {
    path: PathBuf,
    exists: bool,
    header: Option<Header>,
    key: Option<Zeroizing<[u8; KEY_LEN]>>,
    entries: Option<Vec<VaultEntry>>,
    last_activity: Instant,
    autolock_minutes: u64,
}

impl Vault {
    pub fn new(path: PathBuf, autolock_minutes: u64) -> Self {
        let exists = path.is_file();
        let header = if exists { read_header(&path).ok() } else { None };
        Self {
            path,
            exists,
            header,
            key: None,
            entries: None,
            last_activity: Instant::now(),
            autolock_minutes,
        }
    }

    pub fn set_autolock(&mut self, minutes: u64) {
        self.autolock_minutes = minutes;
    }

    pub fn status(&self) -> VaultStatus {
        VaultStatus {
            exists: self.exists,
            unlocked: self.key.is_some() && self.entries.is_some(),
            count: self.entries.as_ref().map(|e| e.len()).unwrap_or(0),
            autolock_minutes: self.autolock_minutes,
            last_activity_ms: now_ms(),
        }
    }

    pub fn create(&mut self, password: &str) -> anyhow::Result<()> {
        if self.exists {
            bail!("a vault already exists");
        }
        validate_password(password)?;
        let mut salt = [0u8; SALT_LEN];
        let mut nonce = [0u8; NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut salt);
        rand::thread_rng().fill_bytes(&mut nonce);
        let header = Header {
            salt,
            nonce,
            m_cost: 65536,
            t_cost: 3,
            p_cost: 4,
        };
        let key = derive_key(password, &salt, header.m_cost, header.t_cost, header.p_cost)?;
        self.header = Some(header);
        self.key = Some(Zeroizing::new(key));
        self.entries = Some(Vec::new());
        self.exists = true;
        self.touch();
        self.save()
    }

    pub fn unlock(&mut self, password: &str) -> anyhow::Result<()> {
        let header = self.header.as_ref().copied().or_else(|| read_header(&self.path).ok()).context("vault is not initialized")?;
        let key = derive_key(password, &header.salt, header.m_cost, header.t_cost, header.p_cost)?;
        let mut file = fs::read(&self.path)?;
        if file.len() < HEADER_LEN + 16 {
            bail!("vault file is damaged");
        }
        let ciphertext = &file[HEADER_LEN..];
        let aad = header_aad(&header);
        let cipher = XChaCha20Poly1305::new(Key::from_slice(&key));
        let plaintext = cipher
            .decrypt(
                XNonce::from_slice(&header.nonce),
                Payload {
                    msg: ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| anyhow!("wrong password or damaged vault"))?;
        let mut plaintext = Zeroizing::new(plaintext);
        let entries: Vec<VaultEntry> = serde_json::from_slice(plaintext.as_slice())
            .map_err(|_| anyhow!("wrong password or damaged vault"))?;
        plaintext.zeroize();
        file.zeroize();
        self.header = Some(header);
        self.key = Some(Zeroizing::new(key));
        self.entries = Some(entries);
        self.exists = true;
        self.touch();
        Ok(())
    }

    pub fn lock(&mut self) {
        if let Some(entries) = self.entries.as_mut() {
            for entry in entries.iter_mut() {
                entry.password.zeroize();
                entry.notes.zeroize();
            }
        }
        if let Some(key) = self.key.as_mut() {
            key.zeroize();
        }
        self.key = None;
        self.entries = None;
    }

    pub fn auto_lock_if_needed(&mut self) {
        if self.autolock_minutes == 0 || self.key.is_none() {
            return;
        }
        if self.last_activity.elapsed() >= Duration::from_secs(self.autolock_minutes * 60) {
            self.lock();
        }
    }

    pub fn touch(&mut self) {
        self.last_activity = Instant::now();
    }

    pub fn list(&mut self) -> anyhow::Result<Vec<VaultEntryView>> {
        self.ensure_unlocked()?;
        self.touch();
        Ok(self
            .entries
            .as_ref()
            .unwrap()
            .iter()
            .map(|e| VaultEntryView {
                id: e.id.clone(),
                title: e.title.clone(),
                username: e.username.clone(),
                url: e.url.clone(),
                notes: e.notes.clone(),
                created: e.created,
            })
            .collect())
    }

    pub fn reveal(&mut self, id: &str) -> anyhow::Result<String> {
        self.ensure_unlocked()?;
        self.touch();
        let entry = self
            .entries
            .as_ref()
            .unwrap()
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| anyhow!("entry not found"))?;
        Ok(entry.password.clone())
    }

    pub fn add(&mut self, title: String, username: String, password: String, url: String, notes: String) -> anyhow::Result<String> {
        self.ensure_unlocked()?;
        if title.trim().is_empty() {
            bail!("add a title");
        }
        let password = if password.is_empty() {
            generate_password(20, true)
        } else {
            password
        };
        let entry = VaultEntry {
            id: random_hex(8),
            title: title.trim().to_string(),
            username: username.trim().to_string(),
            password,
            url: url.trim().to_string(),
            notes,
            created: now_ms(),
        };
        let id = entry.id.clone();
        self.entries.as_mut().unwrap().insert(0, entry);
        self.touch();
        self.save()?;
        Ok(id)
    }

    pub fn update(&mut self, id: &str, title: String, username: String, password: Option<String>, url: String, notes: String) -> anyhow::Result<()> {
        self.ensure_unlocked()?;
        let entry = self
            .entries
            .as_mut()
            .unwrap()
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or_else(|| anyhow!("entry not found"))?;
        entry.title = title.trim().to_string();
        entry.username = username.trim().to_string();
        if let Some(p) = password {
            if !p.is_empty() {
                entry.password = p;
            }
        }
        entry.url = url.trim().to_string();
        entry.notes = notes;
        self.touch();
        self.save()
    }

    pub fn delete(&mut self, id: &str) -> anyhow::Result<()> {
        self.ensure_unlocked()?;
        let entries = self.entries.as_mut().unwrap();
        if let Some(pos) = entries.iter().position(|e| e.id == id) {
            let mut removed = entries.remove(pos);
            removed.password.zeroize();
            removed.notes.zeroize();
        }
        self.touch();
        self.save()
    }

    pub fn export(&self, dest: &Path) -> anyhow::Result<()> {
        if !self.exists {
            bail!("vault is not initialized");
        }
        fs::copy(&self.path, dest)?;
        Ok(())
    }

    fn ensure_unlocked(&mut self) -> anyhow::Result<()> {
        self.auto_lock_if_needed();
        if self.key.is_none() || self.entries.is_none() {
            bail!("vault is locked");
        }
        Ok(())
    }

    fn save(&mut self) -> anyhow::Result<()> {
        let mut header = self.header.as_ref().copied().context("vault is not initialized")?;
        // A nonce must never be reused with the same key. Rotate it for every
        // write, then persist it as part of the header/AAD below.
        rand::thread_rng().fill_bytes(&mut header.nonce);
        self.header = Some(header);
        let key = self.key.as_ref().context("vault is locked")?;
        let entries = self.entries.as_ref().context("vault is locked")?;
        let mut plaintext = serde_json::to_vec(entries)?;
        let cipher = XChaCha20Poly1305::new(Key::from_slice(key.as_ref()));
        let aad = header_aad(&header);
        let ciphertext = cipher
            .encrypt(
                XNonce::from_slice(&header.nonce),
                Payload {
                    msg: &plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| anyhow!("encryption failed"))?;
        plaintext.zeroize();
        let mut out = Vec::with_capacity(HEADER_LEN + ciphertext.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&header.salt);
        out.extend_from_slice(&header.nonce);
        out.extend_from_slice(&header.m_cost.to_le_bytes());
        out.extend_from_slice(&header.t_cost.to_le_bytes());
        out.extend_from_slice(&header.p_cost.to_le_bytes());
        out.extend_from_slice(&ciphertext);
        atomic_write(&self.path, &out)?;
        self.exists = true;
        Ok(())
    }
}

fn validate_password(password: &str) -> anyhow::Result<()> {
    if password.chars().count() < 8 {
        bail!("use at least 8 characters");
    }
    Ok(())
}

fn header_aad(header: &Header) -> Vec<u8> {
    let mut aad = Vec::with_capacity(HEADER_LEN);
    aad.extend_from_slice(MAGIC);
    aad.extend_from_slice(&header.salt);
    aad.extend_from_slice(&header.nonce);
    aad.extend_from_slice(&header.m_cost.to_le_bytes());
    aad.extend_from_slice(&header.t_cost.to_le_bytes());
    aad.extend_from_slice(&header.p_cost.to_le_bytes());
    aad
}

fn read_header(path: &Path) -> anyhow::Result<Header> {
    let bytes = fs::read(path)?;
    if bytes.len() < HEADER_LEN || &bytes[..8] != MAGIC {
        bail!("not a Poetry vault");
    }
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    salt.copy_from_slice(&bytes[8..8 + SALT_LEN]);
    nonce.copy_from_slice(&bytes[8 + SALT_LEN..8 + SALT_LEN + NONCE_LEN]);
    let off = 8 + SALT_LEN + NONCE_LEN;
    let m_cost = u32::from_le_bytes(bytes[off..off + 4].try_into()?);
    let t_cost = u32::from_le_bytes(bytes[off + 4..off + 8].try_into()?);
    let p_cost = u32::from_le_bytes(bytes[off + 8..off + 12].try_into()?);
    if m_cost < 8192 || t_cost < 1 || p_cost < 1 {
        bail!("invalid vault parameters");
    }
    // Refuse hostile or corrupt parameters that would make unlock attempt a
    // multi-gigabyte key derivation.
    if m_cost > 1_048_576 || t_cost > 16 || p_cost > 16 {
        bail!("vault parameters are out of range");
    }
    Ok(Header { salt, nonce, m_cost, t_cost, p_cost })
}

fn derive_key(password: &str, salt: &[u8], m_cost: u32, t_cost: u32, p_cost: u32) -> anyhow::Result<[u8; KEY_LEN]> {
    let params = Params::new(m_cost, t_cost, p_cost, Some(KEY_LEN))
        .map_err(|e| anyhow!("invalid key parameters: {e}"))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; KEY_LEN];
    argon
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| anyhow!("key derivation failed: {e}"))?;
    Ok(key)
}

pub fn generate_password(len: usize, symbols: bool) -> String {
    let len = len.clamp(8, 128);
    let lower = b"abcdefghijkmnopqrstuvwxyz";
    let upper = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    let digits = b"23456789";
    let syms = b"!@#$%^&*-_=+?";
    let mut alphabet: Vec<u8> = lower
        .iter()
        .copied()
        .chain(upper.iter().copied())
        .chain(digits.iter().copied())
        .collect();
    if symbols {
        alphabet.extend_from_slice(syms);
    }
    let mut out: Vec<u8> = Vec::with_capacity(len);
    let mut rng = rand::thread_rng();
    // Guarantee the promised character classes, then fill and shuffle so the
    // guaranteed characters are not always in fixed positions.
    out.push(lower[rng.gen_range(0..lower.len())]);
    out.push(upper[rng.gen_range(0..upper.len())]);
    out.push(digits[rng.gen_range(0..digits.len())]);
    if symbols {
        out.push(syms[rng.gen_range(0..syms.len())]);
    }
    while out.len() < len {
        out.push(alphabet[rng.gen_range(0..alphabet.len())]);
    }
    for i in (1..out.len()).rev() {
        let j = rng.gen_range(0..=i);
        out.swap(i, j);
    }
    String::from_utf8(out).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_vault() -> (Vault, PathBuf) {
        let dir = std::env::temp_dir().join(format!("poetry-vault-test-{}", random_hex(8)));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("vault.pvlt");
        (Vault::new(path.clone(), 0), path)
    }

    #[test]
    fn round_trip_and_tamper() {
        let (mut vault, path) = temp_vault();
        vault.create("correct horse battery").unwrap();
        let id = vault
            .add("Example".into(), "ada@example.com".into(), "S3cret!pass".into(), "https://example.com".into(), "note".into())
            .unwrap();
        assert_eq!(vault.list().unwrap().len(), 1);
        assert_eq!(vault.reveal(&id).unwrap(), "S3cret!pass");
        vault.lock();
        assert!(vault.unlock("wrong password").is_err());
        vault.unlock("correct horse battery").unwrap();
        assert_eq!(vault.list().unwrap()[0].username, "ada@example.com");
        let raw = fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("ada@example.com"));
        let mut tampered = raw.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x40;
        fs::write(&path, &tampered).unwrap();
        let mut vault = Vault::new(path.clone(), 0);
        assert!(vault.unlock("correct horse battery").is_err());
    }

    #[test]
    fn password_generator_length() {
        for _ in 0..32 {
            let p = generate_password(24, true);
            assert_eq!(p.len(), 24);
            assert!(p.chars().any(|c| c.is_ascii_lowercase()));
            assert!(p.chars().any(|c| c.is_ascii_uppercase()));
            assert!(p.chars().any(|c| c.is_ascii_digit()));
            assert!(p.chars().any(|c| "!@#$%^&*-_=+?".contains(c)));
        }
        let plain = generate_password(24, false);
        assert_eq!(plain.len(), 24);
        assert!(plain.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn every_save_rotates_nonce_and_ciphertext() {
        let (mut vault, path) = temp_vault();
        vault.create("correct horse battery").unwrap();
        let first = fs::read(&path).unwrap();
        let nonce_at = 8 + SALT_LEN;
        let first_nonce = first[nonce_at..nonce_at + NONCE_LEN].to_vec();
        vault
            .add(
                "Example".into(),
                "ada@example.com".into(),
                "S3cret!pass".into(),
                "https://example.com".into(),
                "note".into(),
            )
            .unwrap();
        let second = fs::read(&path).unwrap();
        let second_nonce = second[nonce_at..nonce_at + NONCE_LEN].to_vec();
        assert_ne!(first_nonce, second_nonce, "nonce must change on every save");
        assert_ne!(first[HEADER_LEN..], second[HEADER_LEN..], "ciphertext must change");
        vault.lock();
        vault.unlock("correct horse battery").unwrap();
        assert_eq!(vault.list().unwrap().len(), 1);
    }
}
