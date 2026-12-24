use crate::models::{is_valid_day_key, sanitize_device_id, DaySummary, MemoEntry};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use chrono::{DateTime, Utc};
use hkdf::Hkdf;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;
use uuid::Uuid;
use x25519_dalek::{EphemeralSecret, PublicKey, StaticSecret};
use zeroize::Zeroizing;

pub const VAULT_META_FILE: &str = "vault.meta";
pub const VAULT_FILE_EXT: &str = "kmv2";
const LINE_PREFIX: &str = "v2:";

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("主密码不能为空")]
    EmptyPassphrase,
    #[error("密码库尚未初始化，请先设置主密码")]
    NotInitialized,
    #[error("密码库已存在，拒绝重复初始化")]
    AlreadyInitialized,
    #[error("发现已有密文数据，但缺少 vault.meta，已拒绝覆盖以防丢失历史")]
    MissingMetaForExistingVault,
    #[error("主密码错误或 vault.meta 已损坏")]
    InvalidPassphrase,
    #[error("vault.meta 格式无效: {0}")]
    InvalidMeta(String),
    #[error("无效的日期格式: {0}")]
    InvalidDayKey(String),
    #[error("无效的整理周期或标识: {0}")]
    InvalidPeriodKey(String),
    #[error("整理正文不能为空")]
    EmptyDigestContent,
    #[error("加密失败")]
    CryptoFailure,
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON 错误: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KdfParams {
    /// Memory cost in KiB (default: 65536 = 64 MiB)
    pub m_cost: u32,
    /// Iterations (default: 3)
    pub t_cost: u32,
    /// Parallelism lanes (default: 4)
    pub p_cost: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self {
            m_cost: 65_536,
            t_cost: 3,
            p_cost: 4,
        }
    }
}

impl KdfParams {
    /// Lightweight Argon2id parameters strictly for unit tests.
    pub fn fast_for_tests() -> Self {
        Self {
            m_cost: 4096,
            t_cost: 1,
            p_cost: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KdfMeta {
    pub algorithm: String,
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
    pub salt_b64: String,
}

/// Non-secret vault metadata stored alongside daily `.kmv2` shards in `vault/vault.meta`.
/// Migrating or syncing across devices only requires syncing the `vault/` directory and
/// typing your passphrase—no separate key file is ever needed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultMeta {
    pub version: u32,
    pub kdf: KdfMeta,
    pub public_key_b64: String,
    pub wrap_nonce_b64: String,
    pub wrapped_secret_key_b64: String,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password_updated_at: Option<DateTime<Utc>>,
}

impl VaultMeta {
    pub fn load(vault_dir: &Path) -> Result<Self, VaultError> {
        let meta_path = vault_dir.join(VAULT_META_FILE);
        if !meta_path.exists() {
            return Err(VaultError::NotInitialized);
        }
        let text = fs::read_to_string(meta_path)?;
        let meta: VaultMeta = serde_json::from_str(&text)?;
        if meta.version != 2 {
            return Err(VaultError::InvalidMeta(format!(
                "unsupported version {}",
                meta.version
            )));
        }
        if meta.kdf.algorithm != "argon2id" {
            return Err(VaultError::InvalidMeta(format!(
                "unsupported kdf {}",
                meta.kdf.algorithm
            )));
        }
        Ok(meta)
    }

    pub fn public_key_bytes(&self) -> Result<[u8; 32], VaultError> {
        let raw = B64
            .decode(&self.public_key_b64)
            .map_err(|e| VaultError::InvalidMeta(e.to_string()))?;
        raw.try_into()
            .map_err(|_| VaultError::InvalidMeta("public key must be 32 bytes".into()))
    }

    fn save_atomic(&self, vault_dir: &Path) -> Result<(), VaultError> {
        ensure_private_dir(vault_dir)?;
        let meta_path = vault_dir.join(VAULT_META_FILE);
        let tmp_path = vault_dir.join("vault.meta.tmp");
        let bytes = serde_json::to_vec_pretty(self)?;
        {
            let mut file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&tmp_path)?;
            set_file_mode_0600(&tmp_path);
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        fs::rename(&tmp_path, &meta_path)?;
        Ok(())
    }
}

/// Encrypted control records appended to a device shard so deletes are:
/// 1) 100% race-free with concurrent background writes (append-only, never rewriting active files),
/// 2) conflict-free across multi-device cloud sync (deleted entries never resurrect).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "recordType", rename_all = "camelCase")]
enum VaultControlRecord {
    Tombstone {
        target_id: Uuid,
        deleted_at: DateTime<Utc>,
    },
    DayTombstone {
        day_key: String,
        deleted_at: DateTime<Utc>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultInitState {
    Uninitialized,
    Initialized,
    CorruptMissingMeta,
}

pub fn inspect_vault_state(vault_dir: &Path) -> VaultInitState {
    if vault_dir.join(VAULT_META_FILE).exists() {
        return VaultInitState::Initialized;
    }
    if has_existing_kmv2_files(vault_dir) {
        return VaultInitState::CorruptMissingMeta;
    }
    VaultInitState::Uninitialized
}

fn has_existing_kmv2_files(vault_dir: &Path) -> bool {
    let dir_has_kmv2 = |dir: &Path| -> bool {
        let Ok(entries) = fs::read_dir(dir) else {
            return false;
        };
        entries.flatten().any(|e| {
            e.path()
                .extension()
                .and_then(|s| s.to_str())
                .map(|ext| ext == VAULT_FILE_EXT)
                .unwrap_or(false)
        })
    };
    dir_has_kmv2(vault_dir) || dir_has_kmv2(&vault_dir.join(crate::digest::DIGESTS_SUBDIR))
}

/// Extracts `YYYY-MM-DD` from either legacy `YYYY-MM-DD.kmv2` or device-sharded
/// `YYYY-MM-DD.<device_id>.kmv2`.
fn parse_day_key_from_path(path: &Path) -> Option<String> {
    if path.extension().and_then(|s| s.to_str()) != Some(VAULT_FILE_EXT) {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    if is_valid_day_key(stem) {
        return Some(stem.to_string());
    }
    if let Some((day_part, shard_part)) = stem.split_once('.') {
        if is_valid_day_key(day_part)
            && !shard_part.is_empty()
            && shard_part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Some(day_part.to_string());
        }
    }
    None
}

fn day_shard_paths(vault_dir: &Path, day_key: &str) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(vault_dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| parse_day_key_from_path(p).as_deref() == Some(day_key))
        .collect();
    paths.sort();
    paths
}

fn device_shard_path(vault_dir: &Path, day_key: &str, device_id: &str) -> PathBuf {
    let shard = sanitize_device_id(device_id);
    vault_dir.join(format!("{day_key}.{shard}.{VAULT_FILE_EXT}"))
}

/// Initializes a new passphrase-protected vault with an X25519 keypair.
/// Returns `(VaultWriter, VaultReader)` so the app can immediately capture and view.
pub fn init_vault(
    vault_dir: &Path,
    passphrase: &str,
) -> Result<(VaultWriter, VaultReader), VaultError> {
    init_vault_with_device(vault_dir, passphrase, "local", KdfParams::default())
}

pub fn init_vault_with_params(
    vault_dir: &Path,
    passphrase: &str,
    kdf: KdfParams,
) -> Result<(VaultWriter, VaultReader), VaultError> {
    init_vault_with_device(vault_dir, passphrase, "local", kdf)
}

pub fn init_vault_with_device(
    vault_dir: &Path,
    passphrase: &str,
    device_id: &str,
    kdf: KdfParams,
) -> Result<(VaultWriter, VaultReader), VaultError> {
    if passphrase.is_empty() {
        return Err(VaultError::EmptyPassphrase);
    }
    match inspect_vault_state(vault_dir) {
        VaultInitState::Initialized => return Err(VaultError::AlreadyInitialized),
        VaultInitState::CorruptMissingMeta => return Err(VaultError::MissingMetaForExistingVault),
        VaultInitState::Uninitialized => {}
    }

    ensure_private_dir(vault_dir)?;

    let secret = StaticSecret::random_from_rng(OsRng);
    let public = PublicKey::from(&secret);
    let secret_bytes = Zeroizing::new(secret.to_bytes());
    let pub_bytes = public.to_bytes();

    let (salt, wrap_nonce, wrapped_sk) =
        wrap_secret_key(&secret_bytes, &pub_bytes, passphrase, kdf)?;

    let meta = VaultMeta {
        version: 2,
        kdf: KdfMeta {
            algorithm: "argon2id".to_string(),
            m_cost: kdf.m_cost,
            t_cost: kdf.t_cost,
            p_cost: kdf.p_cost,
            salt_b64: B64.encode(salt),
        },
        public_key_b64: B64.encode(pub_bytes),
        wrap_nonce_b64: B64.encode(wrap_nonce),
        wrapped_secret_key_b64: B64.encode(wrapped_sk),
        created_at: Utc::now(),
        password_updated_at: None,
    };
    meta.save_atomic(vault_dir)?;

    let dev = sanitize_device_id(device_id);
    let writer = VaultWriter {
        vault_dir: vault_dir.to_path_buf(),
        public_key: public,
        device_id: dev.clone(),
    };
    let reader = VaultReader {
        vault_dir: vault_dir.to_path_buf(),
        public_key: public,
        secret_key_bytes: secret_bytes,
        device_id: dev,
    };
    Ok((writer, reader))
}

/// Write-only handle holding ONLY the X25519 public key and this device's shard ID.
/// Safe to load automatically at login / boot without asking for any password.
#[derive(Clone)]
pub struct VaultWriter {
    vault_dir: PathBuf,
    public_key: PublicKey,
    device_id: String,
}

impl VaultWriter {
    pub fn open(vault_dir: &Path) -> Result<Self, VaultError> {
        Self::open_with_device(vault_dir, "local")
    }

    pub fn open_with_device(vault_dir: &Path, device_id: &str) -> Result<Self, VaultError> {
        let meta = VaultMeta::load(vault_dir)?;
        let pub_bytes = meta.public_key_bytes()?;
        Ok(Self {
            vault_dir: vault_dir.to_path_buf(),
            public_key: PublicKey::from(pub_bytes),
            device_id: sanitize_device_id(device_id),
        })
    }

    pub fn vault_dir(&self) -> &Path {
        &self.vault_dir
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub fn public_key_bytes(&self) -> [u8; 32] {
        self.public_key.to_bytes()
    }

    pub(crate) fn public_key(&self) -> &PublicKey {
        &self.public_key
    }

    /// Encrypts one entry using an ephemeral X25519 keypair + HKDF-SHA256 + XChaCha20-Poly1305
    /// and appends it under an exclusive file lock to `vault/YYYY-MM-DD.<device_id>.kmv2`.
    pub fn append(&self, entry: &MemoEntry) -> Result<(), VaultError> {
        if !is_valid_day_key(&entry.day_key) {
            return Err(VaultError::InvalidDayKey(entry.day_key.clone()));
        }
        let plaintext = Zeroizing::new(serde_json::to_vec(entry)?);
        append_sealed_record(&self.vault_dir, &self.public_key, &entry.day_key, &self.device_id, &plaintext)
    }
}

/// Unlocked read/manage handle holding the X25519 secret key in zeroized RAM only.
/// Dropping `VaultReader` immediately wipes the secret key from memory.
pub struct VaultReader {
    vault_dir: PathBuf,
    public_key: PublicKey,
    secret_key_bytes: Zeroizing<[u8; 32]>,
    device_id: String,
}

impl VaultReader {
    pub fn unlock(vault_dir: &Path, passphrase: &str) -> Result<Self, VaultError> {
        Self::unlock_with_device(vault_dir, passphrase, "local")
    }

    pub fn unlock_with_device(
        vault_dir: &Path,
        passphrase: &str,
        device_id: &str,
    ) -> Result<Self, VaultError> {
        let meta = VaultMeta::load(vault_dir)?;
        let pub_bytes = meta.public_key_bytes()?;
        let secret_bytes = unwrap_secret_key(&meta, &pub_bytes, passphrase)?;
        let derived_pub = PublicKey::from(&StaticSecret::from(*secret_bytes));
        if derived_pub.to_bytes() != pub_bytes {
            return Err(VaultError::InvalidMeta(
                "public key does not match secret key".into(),
            ));
        }
        Ok(Self {
            vault_dir: vault_dir.to_path_buf(),
            public_key: PublicKey::from(pub_bytes),
            secret_key_bytes: secret_bytes,
            device_id: sanitize_device_id(device_id),
        })
    }

    pub fn vault_dir(&self) -> &Path {
        &self.vault_dir
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub(crate) fn public_key(&self) -> &PublicKey {
        &self.public_key
    }

    pub(crate) fn static_secret(&self) -> StaticSecret {
        StaticSecret::from(*self.secret_key_bytes)
    }

    pub fn writer(&self) -> VaultWriter {
        VaultWriter {
            vault_dir: self.vault_dir.clone(),
            public_key: self.public_key,
            device_id: self.device_id.clone(),
        }
    }

    /// Re-wraps the existing X25519 secret key under a new passphrase in milliseconds
    /// without re-encrypting any historical `.kmv2` shards.
    pub fn change_passphrase(
        vault_dir: &Path,
        old_passphrase: &str,
        new_passphrase: &str,
    ) -> Result<(), VaultError> {
        Self::change_passphrase_with_params(
            vault_dir,
            old_passphrase,
            new_passphrase,
            KdfParams::default(),
        )
    }

    pub fn change_passphrase_with_params(
        vault_dir: &Path,
        old_passphrase: &str,
        new_passphrase: &str,
        kdf: KdfParams,
    ) -> Result<(), VaultError> {
        if new_passphrase.is_empty() {
            return Err(VaultError::EmptyPassphrase);
        }
        let mut meta = VaultMeta::load(vault_dir)?;
        let pub_bytes = meta.public_key_bytes()?;
        let secret_bytes = unwrap_secret_key(&meta, &pub_bytes, old_passphrase)?;

        let (salt, wrap_nonce, wrapped_sk) =
            wrap_secret_key(&secret_bytes, &pub_bytes, new_passphrase, kdf)?;
        meta.kdf = KdfMeta {
            algorithm: "argon2id".to_string(),
            m_cost: kdf.m_cost,
            t_cost: kdf.t_cost,
            p_cost: kdf.p_cost,
            salt_b64: B64.encode(salt),
        };
        meta.wrap_nonce_b64 = B64.encode(wrap_nonce);
        meta.wrapped_secret_key_b64 = B64.encode(wrapped_sk);
        meta.password_updated_at = Some(Utc::now());
        meta.save_atomic(vault_dir)?;
        Ok(())
    }

    pub fn list_day_keys(&self) -> Vec<String> {
        list_day_keys_in_dir(&self.vault_dir)
    }

    /// Reads and merges ALL shards for `day_key` (both legacy `YYYY-MM-DD.kmv2` and every
    /// `YYYY-MM-DD.<device_id>.kmv2`), applies entry & day tombstones, deduplicates by `id`,
    /// and returns entries sorted chronologically.
    pub fn read_day(&self, day_key: &str) -> Result<Vec<MemoEntry>, VaultError> {
        if !is_valid_day_key(day_key) {
            return Err(VaultError::InvalidDayKey(day_key.to_string()));
        }
        let shard_files = day_shard_paths(&self.vault_dir, day_key);
        if shard_files.is_empty() {
            return Ok(Vec::new());
        }

        let static_sk = StaticSecret::from(*self.secret_key_bytes);
        let mut by_id: HashMap<Uuid, MemoEntry> = HashMap::new();
        let mut tombstones: HashSet<Uuid> = HashSet::new();
        let mut latest_day_tombstone: Option<DateTime<Utc>> = None;

        for path in shard_files {
            let Ok(file) = fs::File::open(&path) else {
                continue;
            };
            let _ = file.lock_shared();
            let reader = BufReader::new(&file);
            for line_res in reader.lines() {
                let Ok(line) = line_res else {
                    continue;
                };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(plain) = open_entry(&static_sk, &self.public_key, day_key, trimmed) else {
                    continue;
                };
                if let Ok(ctrl) = serde_json::from_slice::<VaultControlRecord>(&plain) {
                    match ctrl {
                        VaultControlRecord::Tombstone { target_id, .. } => {
                            tombstones.insert(target_id);
                        }
                        VaultControlRecord::DayTombstone {
                            day_key: td,
                            deleted_at,
                        } if td == day_key => {
                            latest_day_tombstone = Some(match latest_day_tombstone {
                                Some(prev) if prev > deleted_at => prev,
                                _ => deleted_at,
                            });
                        }
                        _ => {}
                    }
                    continue;
                }
                if let Ok(entry) = serde_json::from_slice::<MemoEntry>(&plain) {
                    by_id.entry(entry.id).or_insert(entry);
                }
            }
            let _ = file.unlock();
        }

        let mut entries: Vec<MemoEntry> = by_id
            .into_values()
            .filter(|e| {
                if tombstones.contains(&e.id) {
                    return false;
                }
                if let Some(cutoff) = latest_day_tombstone {
                    if e.timestamp <= cutoff {
                        return false;
                    }
                }
                true
            })
            .collect();
        entries.sort_by_key(|e| e.timestamp);
        Ok(entries)
    }

    /// Reads every day in the vault once into a map, used to populate an unlocked in-memory index.
    pub fn load_all_days(&self) -> Result<BTreeMap<String, Vec<MemoEntry>>, VaultError> {
        let mut out = BTreeMap::new();
        for day in self.list_day_keys() {
            let entries = self.read_day(&day)?;
            if !entries.is_empty() {
                out.insert(day, entries);
            }
        }
        Ok(out)
    }

    pub fn day_summaries(&self) -> Result<Vec<DaySummary>, VaultError> {
        let mut summaries = Vec::new();
        for day in self.list_day_keys() {
            let entries = self.read_day(&day)?;
            if let Some(summary) = summarize_day(&day, &entries) {
                summaries.push(summary);
            }
        }
        Ok(summaries)
    }

    pub fn search(
        &self,
        query: &str,
        app_filter: Option<&str>,
        limit: usize,
    ) -> Result<Vec<MemoEntry>, VaultError> {
        let mut results = Vec::new();
        for day in self.list_day_keys() {
            let entries = self.read_day(&day)?;
            for entry in entries.into_iter().rev() {
                if matches_search(&entry, query, app_filter) {
                    results.push(entry);
                    if results.len() >= limit {
                        return Ok(results);
                    }
                }
            }
        }
        Ok(results)
    }

    /// Logically deletes a single entry by appending an encrypted Tombstone record into this
    /// device's shard under an exclusive file lock—zero file rewrites, zero write races,
    /// preserves unreadable lines, and syncs cleanly across devices.
    pub fn delete_entry(&self, day_key: &str, entry_id: Uuid) -> Result<bool, VaultError> {
        if !is_valid_day_key(day_key) {
            return Err(VaultError::InvalidDayKey(day_key.to_string()));
        }
        let current = self.read_day(day_key)?;
        if !current.iter().any(|e| e.id == entry_id) {
            return Ok(false);
        }
        let rec = VaultControlRecord::Tombstone {
            target_id: entry_id,
            deleted_at: Utc::now(),
        };
        let plain = Zeroizing::new(serde_json::to_vec(&rec)?);
        append_sealed_record(&self.vault_dir, &self.public_key, day_key, &self.device_id, &plain)?;
        Ok(true)
    }

    /// Logically deletes all entries in `day_key` up to the current timestamp by appending an
    /// encrypted DayTombstone into this device's shard. Syncs cleanly across devices.
    pub fn delete_day(&self, day_key: &str) -> Result<bool, VaultError> {
        if !is_valid_day_key(day_key) {
            return Err(VaultError::InvalidDayKey(day_key.to_string()));
        }
        let current = self.read_day(day_key)?;
        if current.is_empty() {
            return Ok(false);
        }
        let max_ts = current
            .iter()
            .map(|e| e.timestamp)
            .max()
            .unwrap_or_else(Utc::now);
        let cutoff = max_ts.max(Utc::now());
        let rec = VaultControlRecord::DayTombstone {
            day_key: day_key.to_string(),
            deleted_at: cutoff,
        };
        let plain = Zeroizing::new(serde_json::to_vec(&rec)?);
        append_sealed_record(&self.vault_dir, &self.public_key, day_key, &self.device_id, &plain)?;
        Ok(true)
    }
}

pub fn summarize_day(day_key: &str, entries: &[MemoEntry]) -> Option<DaySummary> {
    if entries.is_empty() {
        return None;
    }
    let char_count: usize = entries
        .iter()
        .map(|e| e.edited_text.chars().count())
        .sum();
    let apps: BTreeSet<String> = entries.iter().map(|e| e.app_name.clone()).collect();
    Some(DaySummary {
        day_key: day_key.to_string(),
        entry_count: entries.len(),
        char_count,
        apps: apps.into_iter().collect(),
    })
}

pub fn matches_search(entry: &MemoEntry, query: &str, app_filter: Option<&str>) -> bool {
    let q = query.trim().to_lowercase();
    if let Some(af) = app_filter {
        let af_trim = af.trim().to_lowercase();
        if !af_trim.is_empty() && !entry.app_name.to_lowercase().contains(&af_trim) {
            return false;
        }
    }
    if !q.is_empty() {
        let hay_edited = entry.edited_text.to_lowercase();
        let hay_raw = entry.raw_text.to_lowercase();
        let hay_app = entry.app_name.to_lowercase();
        let matches_title = entry
            .window_title
            .as_deref()
            .map(|t| t.to_lowercase().contains(&q))
            .unwrap_or(false);
        let matches_url = entry
            .context_url
            .as_deref()
            .map(|u| u.to_lowercase().contains(&q))
            .unwrap_or(false);
        if !hay_edited.contains(&q)
            && !hay_raw.contains(&q)
            && !hay_app.contains(&q)
            && !matches_title
            && !matches_url
        {
            return false;
        }
    }
    true
}

pub fn list_day_keys_in_dir(vault_dir: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(vault_dir) else {
        return Vec::new();
    };
    let mut unique: BTreeSet<String> = BTreeSet::new();
    for entry in rd.flatten() {
        if let Some(day_key) = parse_day_key_from_path(&entry.path()) {
            unique.insert(day_key);
        }
    }
    unique.into_iter().rev().collect()
}

fn append_sealed_record(
    vault_dir: &Path,
    public_key: &PublicKey,
    day_key: &str,
    device_id: &str,
    plaintext: &[u8],
) -> Result<(), VaultError> {
    ensure_private_dir(vault_dir)?;
    let sealed_line = seal_entry(public_key, day_key, plaintext)?;
    let file_path = device_shard_path(vault_dir, day_key, device_id);
    append_sealed_line_to_path(&file_path, &sealed_line)
}

pub(crate) fn append_sealed_line_to_path(
    file_path: &Path,
    sealed_line: &str,
) -> Result<(), VaultError> {
    if let Some(parent) = file_path.parent() {
        ensure_private_dir(parent)?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(file_path)?;
    set_file_mode_0600(file_path);
    file.lock()?;
    let write_res = (|| -> std::io::Result<()> {
        file.write_all(sealed_line.as_bytes())?;
        file.write_all(b"\n")?;
        file.flush()?;
        Ok(())
    })();
    let _ = file.unlock();
    write_res?;
    Ok(())
}

fn derive_kek(
    passphrase: &str,
    salt: &[u8],
    kdf: KdfParams,
) -> Result<Zeroizing<[u8; 32]>, VaultError> {
    let params = Params::new(kdf.m_cost, kdf.t_cost, kdf.p_cost, Some(32))
        .map_err(|e| VaultError::InvalidMeta(e.to_string()))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut *key)
        .map_err(|_| VaultError::CryptoFailure)?;
    Ok(key)
}

fn wrap_aad(pub_bytes: &[u8; 32]) -> Vec<u8> {
    let mut aad = Vec::with_capacity(22 + 32);
    aad.extend_from_slice(b"keymemo:v2:secret_key:");
    aad.extend_from_slice(pub_bytes);
    aad
}

fn wrap_secret_key(
    secret_bytes: &[u8; 32],
    pub_bytes: &[u8; 32],
    passphrase: &str,
    kdf: KdfParams,
) -> Result<([u8; 16], [u8; 24], Vec<u8>), VaultError> {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);

    let kek = derive_kek(passphrase, &salt, kdf)?;
    let cipher = XChaCha20Poly1305::new((&*kek).into());
    let aad = wrap_aad(pub_bytes);
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: secret_bytes.as_slice(),
                aad: &aad,
            },
        )
        .map_err(|_| VaultError::CryptoFailure)?;
    Ok((salt, nonce, ct))
}

fn unwrap_secret_key(
    meta: &VaultMeta,
    pub_bytes: &[u8; 32],
    passphrase: &str,
) -> Result<Zeroizing<[u8; 32]>, VaultError> {
    let salt = B64
        .decode(&meta.kdf.salt_b64)
        .map_err(|e| VaultError::InvalidMeta(e.to_string()))?;
    let nonce = B64
        .decode(&meta.wrap_nonce_b64)
        .map_err(|e| VaultError::InvalidMeta(e.to_string()))?;
    let wrapped = B64
        .decode(&meta.wrapped_secret_key_b64)
        .map_err(|e| VaultError::InvalidMeta(e.to_string()))?;
    if nonce.len() != 24 {
        return Err(VaultError::InvalidMeta("wrap_nonce must be 24 bytes".into()));
    }

    let kdf = KdfParams {
        m_cost: meta.kdf.m_cost,
        t_cost: meta.kdf.t_cost,
        p_cost: meta.kdf.p_cost,
    };
    let kek = derive_kek(passphrase, &salt, kdf)?;
    let cipher = XChaCha20Poly1305::new((&*kek).into());
    let aad = wrap_aad(pub_bytes);
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &wrapped,
                    aad: &aad,
                },
            )
            .map_err(|_| VaultError::InvalidPassphrase)?,
    );
    let arr: [u8; 32] = plain
        .as_slice()
        .try_into()
        .map_err(|_| VaultError::InvalidMeta("unwrapped secret key length invalid".into()))?;
    Ok(Zeroizing::new(arr))
}

fn derive_entry_key(
    shared: &[u8; 32],
    ephemeral_pub: &[u8; 32],
    vault_pub: &[u8; 32],
) -> Result<Zeroizing<[u8; 32]>, VaultError> {
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(ephemeral_pub);
    salt[32..].copy_from_slice(vault_pub);
    let hk = Hkdf::<Sha256>::new(Some(&salt), shared);
    let mut out = Zeroizing::new([0u8; 32]);
    hk.expand(b"keymemo:v2:entry", &mut *out)
        .map_err(|_| VaultError::CryptoFailure)?;
    Ok(out)
}

fn entry_aad(day_key: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(17 + day_key.len());
    aad.extend_from_slice(b"keymemo:v2:entry:");
    aad.extend_from_slice(day_key.as_bytes());
    aad
}

fn seal_entry(
    vault_pub: &PublicKey,
    day_key: &str,
    plaintext: &[u8],
) -> Result<String, VaultError> {
    let aad = entry_aad(day_key);
    seal_with_aad(vault_pub, &aad, plaintext)
}

pub(crate) fn seal_with_aad(
    vault_pub: &PublicKey,
    aad: &[u8],
    plaintext: &[u8],
) -> Result<String, VaultError> {
    let eph_sk = EphemeralSecret::random_from_rng(OsRng);
    let eph_pk = PublicKey::from(&eph_sk);
    let shared = Zeroizing::new(eph_sk.diffie_hellman(vault_pub).to_bytes());
    let entry_key = derive_entry_key(&shared, &eph_pk.to_bytes(), &vault_pub.to_bytes())?;

    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);

    let cipher = XChaCha20Poly1305::new((&*entry_key).into());
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| VaultError::CryptoFailure)?;

    let mut blob = Vec::with_capacity(32 + 24 + ct.len());
    blob.extend_from_slice(&eph_pk.to_bytes());
    blob.extend_from_slice(&nonce);
    blob.extend_from_slice(&ct);

    Ok(format!("{LINE_PREFIX}{}", B64.encode(&blob)))
}

fn open_entry(
    vault_sk: &StaticSecret,
    vault_pub: &PublicKey,
    day_key: &str,
    line: &str,
) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let aad = entry_aad(day_key);
    open_with_aad(vault_sk, vault_pub, &aad, line)
}

pub(crate) fn open_with_aad(
    vault_sk: &StaticSecret,
    vault_pub: &PublicKey,
    aad: &[u8],
    line: &str,
) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let payload_b64 = line
        .strip_prefix(LINE_PREFIX)
        .ok_or(VaultError::CryptoFailure)?;
    let blob = B64
        .decode(payload_b64)
        .map_err(|_| VaultError::CryptoFailure)?;
    if blob.len() < 32 + 24 + 16 {
        return Err(VaultError::CryptoFailure);
    }

    let mut eph_pub_bytes = [0u8; 32];
    eph_pub_bytes.copy_from_slice(&blob[0..32]);
    let nonce = &blob[32..56];
    let ct = &blob[56..];

    let eph_pk = PublicKey::from(eph_pub_bytes);
    let shared = Zeroizing::new(vault_sk.diffie_hellman(&eph_pk).to_bytes());
    let entry_key = derive_entry_key(&shared, &eph_pub_bytes, &vault_pub.to_bytes())?;

    let cipher = XChaCha20Poly1305::new((&*entry_key).into());
    let plain = cipher
        .decrypt(
            XNonce::from_slice(nonce),
            Payload { msg: ct, aad },
        )
        .map_err(|_| VaultError::CryptoFailure)?;
    Ok(Zeroizing::new(plain))
}

fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn set_file_mode_0600(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}
