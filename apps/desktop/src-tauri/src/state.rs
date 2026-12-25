use keymemo_core::{
    create_platform_capture, digests_dir_signature, inspect_vault_state, list_day_keys_in_dir,
    matches_digest_search, matches_search, summarize_day, CaptureBackend, CaptureCallbacks,
    CaptureStatus, DaySummary, DigestPeriod, DigestRecord, KeyMemoConfig, KeyMemoPaths, MemoEntry,
    PermissionState, VaultInitState, VaultReader, VaultWriter,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use uuid::Uuid;
use zeroize::Zeroize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppOverview {
    pub vault_state: VaultInitState,
    pub unlocked: bool,
    pub vault_dir: String,
    pub day_count: usize,
    pub capture_status: CaptureStatus,
    pub permissions: PermissionState,
    pub is_paused: bool,
    pub secure_input_active: bool,
    pub session_captured_count: usize,
    pub platform: String,
    pub biometric_available: bool,
    pub biometric_enabled: bool,
    pub config: KeyMemoConfig,
}

/// Unlocked in-memory session holding both the zeroized X25519 secret key (`VaultReader`)
/// and a decrypted day index so day switching, search, and exports complete in <1 ms.
/// Dropping `UnlockedSession` wipes every cached plaintext string and the secret key from RAM.
pub struct UnlockedSession {
    pub reader: VaultReader,
    pub days: BTreeMap<String, Vec<MemoEntry>>,
    pub digests: BTreeMap<(DigestPeriod, String), DigestRecord>,
    pub digests_sig: u64,
}

impl Drop for UnlockedSession {
    fn drop(&mut self) {
        for entries in self.days.values_mut() {
            for e in entries.iter_mut() {
                e.edited_text.zeroize();
                e.raw_text.zeroize();
                e.app_name.zeroize();
                e.app_bundle_id.zeroize();
                if let Some(t) = e.window_title.as_mut() {
                    t.zeroize();
                }
                if let Some(u) = e.context_url.as_mut() {
                    u.zeroize();
                }
            }
            entries.clear();
        }
        self.days.clear();
        for d in self.digests.values_mut() {
            d.zeroize_sensitive();
        }
        self.digests.clear();
    }
}

impl UnlockedSession {
    pub fn from_reader(reader: VaultReader) -> Result<Self, String> {
        let days = reader.load_all_days().map_err(|e| e.to_string())?;
        let digests_sig = digests_dir_signature(reader.vault_dir());
        let digests = reader.load_all_digests().map_err(|e| e.to_string())?;
        Ok(Self {
            reader,
            days,
            digests,
            digests_sig,
        })
    }

    pub fn refresh_digests_if_changed(&mut self) -> Result<bool, String> {
        let sig = digests_dir_signature(self.reader.vault_dir());
        if sig == self.digests_sig {
            return Ok(false);
        }
        let fresh = self.reader.load_all_digests().map_err(|e| e.to_string())?;
        for d in self.digests.values_mut() {
            d.zeroize_sensitive();
        }
        self.digests = fresh;
        self.digests_sig = sig;
        Ok(true)
    }

    pub fn list_digests(&mut self, period: Option<DigestPeriod>) -> Result<Vec<DigestRecord>, String> {
        let _ = self.refresh_digests_if_changed()?;
        let mut out: Vec<DigestRecord> = self
            .digests
            .values()
            .filter(|d| period.map(|p| d.period == p).unwrap_or(true))
            .cloned()
            .collect();
        out.sort_by(|a, b| {
            a.period
                .cmp(&b.period)
                .then_with(|| b.period_key.cmp(&a.period_key))
        });
        Ok(out)
    }

    pub fn get_digest(
        &mut self,
        period: DigestPeriod,
        period_key: &str,
    ) -> Result<Option<DigestRecord>, String> {
        let _ = self.refresh_digests_if_changed()?;
        Ok(self.digests.get(&(period, period_key.to_string())).cloned())
    }

    pub fn save_digest(
        &mut self,
        period: DigestPeriod,
        period_key: String,
        title: String,
        content: String,
        tags: Vec<String>,
        generator: Option<String>,
    ) -> Result<DigestRecord, String> {
        let rec = DigestRecord::new(period, period_key.clone(), title, content, tags, generator);
        self.reader
            .writer()
            .save_digest(&rec)
            .map_err(|e| e.to_string())?;
        if let Some(mut old) = self.digests.insert((period, period_key), rec.clone()) {
            old.zeroize_sensitive();
        }
        self.digests_sig = digests_dir_signature(self.reader.vault_dir());
        Ok(rec)
    }

    pub fn delete_digest(&mut self, period: DigestPeriod, period_key: &str) -> Result<bool, String> {
        let deleted = self
            .reader
            .delete_digest(period, period_key)
            .map_err(|e| e.to_string())?;
        if deleted {
            if let Some(mut old) = self.digests.remove(&(period, period_key.to_string())) {
                old.zeroize_sensitive();
            }
            self.digests_sig = digests_dir_signature(self.reader.vault_dir());
        }
        Ok(deleted)
    }

    pub fn search_digests(&mut self, query: &str, limit: usize) -> Result<Vec<DigestRecord>, String> {
        let _ = self.refresh_digests_if_changed()?;
        let mut matches: Vec<DigestRecord> = self
            .digests
            .values()
            .filter(|d| matches_digest_search(d, query))
            .cloned()
            .collect();
        matches.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        matches.truncate(limit);
        Ok(matches)
    }

    pub fn insert_entry(&mut self, entry: MemoEntry) {
        let list = self.days.entry(entry.day_key.clone()).or_default();
        if list.iter().any(|e| e.id == entry.id) {
            return;
        }
        let needs_sort = list
            .last()
            .map(|last| entry.timestamp < last.timestamp)
            .unwrap_or(false);
        list.push(entry);
        if needs_sort {
            list.sort_by_key(|e| e.timestamp);
        }
    }

    pub fn day_summaries(&self) -> Vec<DaySummary> {
        self.days
            .iter()
            .rev()
            .filter_map(|(day_key, entries)| summarize_day(day_key, entries))
            .collect()
    }

    pub fn day_entries(&self, day_key: &str) -> Vec<MemoEntry> {
        self.days.get(day_key).cloned().unwrap_or_default()
    }

    pub fn search(&self, query: &str, app_filter: Option<&str>, limit: usize) -> Vec<MemoEntry> {
        let mut results = Vec::new();
        for entries in self.days.values().rev() {
            for entry in entries.iter().rev() {
                if matches_search(entry, query, app_filter) {
                    results.push(entry.clone());
                    if results.len() >= limit {
                        return results;
                    }
                }
            }
        }
        results
    }

    pub fn delete_entry(&mut self, day_key: &str, entry_id: Uuid) -> Result<bool, String> {
        let deleted = self
            .reader
            .delete_entry(day_key, entry_id)
            .map_err(|e| e.to_string())?;
        if deleted {
            let remove_day = if let Some(list) = self.days.get_mut(day_key) {
                list.retain(|e| {
                    if e.id == entry_id {
                        false
                    } else {
                        true
                    }
                });
                list.is_empty()
            } else {
                false
            };
            if remove_day {
                self.days.remove(day_key);
            }
        }
        Ok(deleted)
    }

    pub fn delete_day(&mut self, day_key: &str) -> Result<bool, String> {
        let deleted = self
            .reader
            .delete_day(day_key)
            .map_err(|e| e.to_string())?;
        if deleted {
            if let Some(mut entries) = self.days.remove(day_key) {
                for e in entries.iter_mut() {
                    e.edited_text.zeroize();
                    e.raw_text.zeroize();
                }
            }
        }
        Ok(deleted)
    }
}

pub struct AppState {
    pub config: Mutex<KeyMemoConfig>,
    pub vault_dir: Mutex<PathBuf>,
    /// Public-key-only writer: loaded automatically on boot without any password.
    pub writer: Arc<Mutex<Option<VaultWriter>>>,
    /// Unlocked secret-key reader + decrypted RAM index: cleared & zeroized on lock/sleep/close.
    pub session: Arc<Mutex<Option<UnlockedSession>>>,
    pub last_unlock_activity: Mutex<Instant>,
    pub capture: Mutex<Box<dyn CaptureBackend>>,
    pub capture_status: Arc<Mutex<CaptureStatus>>,
    pub is_paused: AtomicBool,
    pub secure_input_active: Arc<AtomicBool>,
    pub session_captured_count: Arc<AtomicUsize>,
    pub biometric_available: AtomicBool,
    pub biometric_enabled: AtomicBool,
}

impl AppState {
    pub fn new() -> Self {
        let config = KeyMemoConfig::load_or_default(&KeyMemoPaths::config_file());
        let vault_dir = KeyMemoPaths::resolve_vault_dir(&config);

        let initial_writer = if inspect_vault_state(&vault_dir) == VaultInitState::Initialized {
            VaultWriter::open_with_device(&vault_dir, &config.device_id).ok()
        } else {
            None
        };

        let capture = create_platform_capture();
        let initial_status = capture.status();
        let bio_avail = crate::biometric::is_available();
        let bio_enabled = crate::biometric::has_secret(&vault_dir);

        Self {
            config: Mutex::new(config),
            vault_dir: Mutex::new(vault_dir),
            writer: Arc::new(Mutex::new(initial_writer)),
            session: Arc::new(Mutex::new(None)),
            last_unlock_activity: Mutex::new(Instant::now()),
            capture: Mutex::new(capture),
            capture_status: Arc::new(Mutex::new(initial_status)),
            is_paused: AtomicBool::new(false),
            secure_input_active: Arc::new(AtomicBool::new(false)),
            session_captured_count: Arc::new(AtomicUsize::new(0)),
            biometric_available: AtomicBool::new(bio_avail),
            biometric_enabled: AtomicBool::new(bio_enabled),
        }
    }

    pub fn refresh_biometric_status(&self) {
        let vault_dir = self.current_vault_dir();
        self.biometric_available
            .store(crate::biometric::is_available(), Ordering::SeqCst);
        self.biometric_enabled
            .store(crate::biometric::has_secret(&vault_dir), Ordering::SeqCst);
    }

    pub fn current_vault_dir(&self) -> PathBuf {
        self.vault_dir.lock().unwrap().clone()
    }

    pub fn current_device_id(&self) -> String {
        self.config.lock().unwrap().device_id.clone()
    }

    pub fn is_unlocked(&self) -> bool {
        self.session.lock().unwrap().is_some()
    }

    pub fn touch_activity(&self) {
        *self.last_unlock_activity.lock().unwrap() = Instant::now();
    }

    /// Drops & zeroizes both the secret key and in-memory plaintext cache while keeping
    /// background public-key capture alive.
    pub fn lock_vault(&self) -> bool {
        let mut guard = self.session.lock().unwrap();
        let was_unlocked = guard.is_some();
        *guard = None;
        was_unlocked
    }

    pub fn set_unlocked(&self, writer: VaultWriter, session: UnlockedSession) {
        *self.writer.lock().unwrap() = Some(writer);
        *self.session.lock().unwrap() = Some(session);
        self.touch_activity();
    }

    pub fn overview(&self) -> AppOverview {
        let vault_dir = self.current_vault_dir();
        let vault_state = inspect_vault_state(&vault_dir);
        let (unlocked, day_count) = {
            let guard = self.session.lock().unwrap();
            match guard.as_ref() {
                Some(sess) => (true, sess.days.len()),
                None => (false, list_day_keys_in_dir(&vault_dir).len()),
            }
        };
        let config = self.config.lock().unwrap().clone();
        let permissions = self.capture.lock().unwrap().check_permissions();
        let capture_status = self.capture_status.lock().unwrap().clone();

        AppOverview {
            vault_state,
            unlocked,
            vault_dir: vault_dir.display().to_string(),
            day_count,
            capture_status,
            permissions,
            is_paused: self.is_paused.load(Ordering::SeqCst),
            secure_input_active: self.secure_input_active.load(Ordering::SeqCst),
            session_captured_count: self.session_captured_count.load(Ordering::SeqCst),
            platform: std::env::consts::OS.to_string(),
            biometric_available: self.biometric_available.load(Ordering::SeqCst),
            biometric_enabled: self.biometric_enabled.load(Ordering::SeqCst),
            config,
        }
    }

    pub fn start_capture_if_ready<FEntry, FStatus, FLock>(
        &self,
        on_entry_notify: FEntry,
        on_status_notify: FStatus,
        on_system_lock_notify: FLock,
    ) -> CaptureStatus
    where
        FEntry: Fn(String) + Send + Sync + 'static,
        FStatus: Fn(CaptureStatus) + Send + Sync + 'static,
        FLock: Fn() + Send + Sync + 'static,
    {
        if self.writer.lock().unwrap().is_none() {
            let st = CaptureStatus::Paused;
            *self.capture_status.lock().unwrap() = st.clone();
            return st;
        }

        let writer_arc = self.writer.clone();
        let session_arc = self.session.clone();
        let counter_arc = self.session_captured_count.clone();
        let secure_arc = self.secure_input_active.clone();
        let status_arc = self.capture_status.clone();
        let notify_entry = Arc::new(on_entry_notify);
        let notify_status = Arc::new(on_status_notify);
        let notify_lock = Arc::new(on_system_lock_notify);

        let callbacks = CaptureCallbacks {
            on_entry: Arc::new(move |entry: MemoEntry| {
                let day_key = entry.day_key.clone();
                let wrote = {
                    let guard = writer_arc.lock().unwrap();
                    if let Some(w) = guard.as_ref() {
                        w.append(&entry).is_ok()
                    } else {
                        false
                    }
                };
                if wrote {
                    if let Ok(mut sess_guard) = session_arc.lock() {
                        if let Some(sess) = sess_guard.as_mut() {
                            sess.insert_entry(entry);
                        }
                    }
                    counter_arc.fetch_add(1, Ordering::SeqCst);
                    (notify_entry)(day_key);
                }
            }),
            on_secure_input: Arc::new(move |active: bool| {
                secure_arc.store(active, Ordering::SeqCst);
            }),
            on_status: Arc::new(move |st: CaptureStatus| {
                *status_arc.lock().unwrap() = st.clone();
                (notify_status)(st);
            }),
            on_system_lock: Arc::new(move || {
                (notify_lock)();
            }),
        };

        let cfg = self.config.lock().unwrap().clone();
        let status = self.capture.lock().unwrap().start(cfg, callbacks);
        *self.capture_status.lock().unwrap() = status.clone();
        status
    }
}
