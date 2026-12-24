use crate::crypto::{
    append_sealed_line_to_path, open_with_aad, seal_with_aad, VaultError, VaultReader, VaultWriter,
    VAULT_FILE_EXT,
};
use crate::export::Exporter;
use crate::models::{sanitize_device_id, MemoEntry};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, Utc, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::UNIX_EPOCH;
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

pub const DIGESTS_SUBDIR: &str = "digests";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DigestPeriod {
    Day,
    Week,
    Month,
    Year,
}

impl DigestPeriod {
    pub const ALL: [DigestPeriod; 4] = [
        DigestPeriod::Day,
        DigestPeriod::Week,
        DigestPeriod::Month,
        DigestPeriod::Year,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            DigestPeriod::Day => "day",
            DigestPeriod::Week => "week",
            DigestPeriod::Month => "month",
            DigestPeriod::Year => "year",
        }
    }

    pub fn key_for_date(&self, date: NaiveDate) -> String {
        match self {
            DigestPeriod::Day => date.format("%Y-%m-%d").to_string(),
            DigestPeriod::Week => {
                let iso = date.iso_week();
                format!("{:04}-W{:02}", iso.year(), iso.week())
            }
            DigestPeriod::Month => format!("{:04}-{:02}", date.year(), date.month()),
            DigestPeriod::Year => format!("{:04}", date.year()),
        }
    }

    pub fn current_local_key(&self) -> String {
        self.key_for_date(Local::now().date_naive())
    }

    pub fn validate_key(&self, key: &str) -> bool {
        self.day_range(key).is_some()
    }

    /// Returns the inclusive `(start_date, end_date)` calendar range for a valid period key.
    pub fn day_range(&self, key: &str) -> Option<(NaiveDate, NaiveDate)> {
        let b = key.as_bytes();
        match self {
            DigestPeriod::Day => {
                if b.len() != 10
                    || b[4] != b'-'
                    || b[7] != b'-'
                    || !b[0..4].iter().all(|c| c.is_ascii_digit())
                    || !b[5..7].iter().all(|c| c.is_ascii_digit())
                    || !b[8..10].iter().all(|c| c.is_ascii_digit())
                {
                    return None;
                }
                let d = NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()?;
                Some((d, d))
            }
            DigestPeriod::Week => {
                if b.len() != 8
                    || b[4] != b'-'
                    || b[5] != b'W'
                    || !b[0..4].iter().all(|c| c.is_ascii_digit())
                    || !b[6..8].iter().all(|c| c.is_ascii_digit())
                {
                    return None;
                }
                let year: i32 = key[0..4].parse().ok()?;
                let week: u32 = key[6..8].parse().ok()?;
                let mon = NaiveDate::from_isoywd_opt(year, week, Weekday::Mon)?;
                let sun = mon + Duration::days(6);
                Some((mon, sun))
            }
            DigestPeriod::Month => {
                if b.len() != 7
                    || b[4] != b'-'
                    || !b[0..4].iter().all(|c| c.is_ascii_digit())
                    || !b[5..7].iter().all(|c| c.is_ascii_digit())
                {
                    return None;
                }
                let year: i32 = key[0..4].parse().ok()?;
                let month: u32 = key[5..7].parse().ok()?;
                let first = NaiveDate::from_ymd_opt(year, month, 1)?;
                let next_month_first = if month == 12 {
                    NaiveDate::from_ymd_opt(year + 1, 1, 1)?
                } else {
                    NaiveDate::from_ymd_opt(year, month + 1, 1)?
                };
                let last = next_month_first - Duration::days(1);
                Some((first, last))
            }
            DigestPeriod::Year => {
                if b.len() != 4 || !b.iter().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                let year: i32 = key.parse().ok()?;
                let first = NaiveDate::from_ymd_opt(year, 1, 1)?;
                let last = NaiveDate::from_ymd_opt(year, 12, 31)?;
                Some((first, last))
            }
        }
    }

    pub fn is_finished_relative_to(&self, key: &str, today: NaiveDate) -> bool {
        self.day_range(key)
            .map(|(_, end)| end < today)
            .unwrap_or(false)
    }
}

impl fmt::Display for DigestPeriod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DigestPeriod {
    type Err = VaultError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "day" | "daily" => Ok(DigestPeriod::Day),
            "week" | "weekly" => Ok(DigestPeriod::Week),
            "month" | "monthly" => Ok(DigestPeriod::Month),
            "year" | "yearly" => Ok(DigestPeriod::Year),
            other => Err(VaultError::InvalidPeriodKey(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DigestRecord {
    pub id: Uuid,
    pub period: DigestPeriod,
    pub period_key: String,
    #[serde(default)]
    pub title: String,
    pub content: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl DigestRecord {
    pub fn new(
        period: DigestPeriod,
        period_key: impl Into<String>,
        title: impl Into<String>,
        content: impl Into<String>,
        tags: Vec<String>,
        generator: Option<String>,
    ) -> Self {
        let now = Utc::now();
        let cleaned_tags = clean_tags(tags);
        let cleaned_gen = generator.and_then(|g| {
            let t = g.trim().to_string();
            if t.is_empty() { None } else { Some(t) }
        });
        Self {
            id: Uuid::new_v4(),
            period,
            period_key: period_key.into(),
            title: title.into().trim().to_string(),
            content: content.into().trim().to_string(),
            tags: cleaned_tags,
            generator: cleaned_gen,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn zeroize_sensitive(&mut self) {
        self.title.zeroize();
        self.content.zeroize();
        for t in self.tags.iter_mut() {
            t.zeroize();
        }
        self.tags.clear();
        if let Some(g) = self.generator.as_mut() {
            g.zeroize();
        }
    }
}

fn clean_tags(tags: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for raw in tags {
        let trimmed = raw.trim().trim_start_matches('#').trim();
        if !trimmed.is_empty() && !out.iter().any(|existing: &String| existing.eq_ignore_ascii_case(trimmed)) {
            out.push(trimmed.to_string());
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PendingDigestReason {
    Missing,
    Stale,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDigest {
    pub period: DigestPeriod,
    pub period_key: String,
    pub reason: PendingDigestReason,
    pub source_entry_count: usize,
    pub source_latest_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing_updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodSources {
    pub period: DigestPeriod,
    pub period_key: String,
    pub start_day: String,
    pub end_day: String,
    pub raw_entry_count: usize,
    pub child_digest_count: usize,
    pub fallback_day_count: usize,
    pub markdown: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "recordType", rename_all = "camelCase")]
enum DigestControlRecord {
    DigestTombstone {
        period: DigestPeriod,
        period_key: String,
        deleted_at: DateTime<Utc>,
    },
}

fn digest_aad(period: DigestPeriod) -> Vec<u8> {
    let p = period.as_str();
    let mut aad = Vec::with_capacity(18 + p.len());
    aad.extend_from_slice(b"keymemo:v2:digest:");
    aad.extend_from_slice(p.as_bytes());
    aad
}

fn digests_dir(vault_dir: &Path) -> PathBuf {
    vault_dir.join(DIGESTS_SUBDIR)
}

fn digest_device_shard_path(vault_dir: &Path, period: DigestPeriod, device_id: &str) -> PathBuf {
    let shard = sanitize_device_id(device_id);
    digests_dir(vault_dir).join(format!("{}.{}.{}", period.as_str(), shard, VAULT_FILE_EXT))
}

fn digest_shard_paths(vault_dir: &Path, period: DigestPeriod) -> Vec<PathBuf> {
    let dir = digests_dir(vault_dir);
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let prefix = format!("{}.", period.as_str());
    let mut paths: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().and_then(|s| s.to_str()) == Some(VAULT_FILE_EXT)
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .map(|stem| stem == period.as_str() || stem.starts_with(&prefix))
                    .unwrap_or(false)
        })
        .collect();
    paths.sort();
    paths
}

/// Computes a fast metadata signature for `vault/digests/` so unlocked desktop sessions
/// can detect external CLI writes without decrypting on every poll.
pub fn digests_dir_signature(vault_dir: &Path) -> u64 {
    let dir = digests_dir(vault_dir);
    let Ok(rd) = fs::read_dir(dir) else {
        return 0;
    };
    let mut items: Vec<(String, u64, u128)> = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some(VAULT_FILE_EXT) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if let Ok(meta) = entry.metadata() {
            let len = meta.len();
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            items.push((name, len, mtime));
        }
    }
    items.sort();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    items.hash(&mut hasher);
    hasher.finish()
}

impl VaultWriter {
    /// Encrypts a digest using the vault's X25519 public key (no passphrase required)
    /// and appends it under an exclusive file lock to `vault/digests/<period>.<device_id>.kmv2`.
    pub fn save_digest(&self, record: &DigestRecord) -> Result<(), VaultError> {
        if !record.period.validate_key(&record.period_key) {
            return Err(VaultError::InvalidPeriodKey(format!(
                "{}:{}",
                record.period, record.period_key
            )));
        }
        if record.content.trim().is_empty() {
            return Err(VaultError::EmptyDigestContent);
        }
        let plaintext = Zeroizing::new(serde_json::to_vec(record)?);
        let aad = digest_aad(record.period);
        let sealed_line = seal_with_aad(self.public_key(), &aad, &plaintext)?;
        let file_path = digest_device_shard_path(self.vault_dir(), record.period, self.device_id());
        append_sealed_line_to_path(&file_path, &sealed_line)
    }
}

impl VaultReader {
    /// Reads all active digests for a single period, merging across device shards,
    /// keeping the newest `updated_at` version per `period_key`, and applying tombstones.
    pub fn read_digests_for_period(&self, period: DigestPeriod) -> Result<Vec<DigestRecord>, VaultError> {
        let shard_files = digest_shard_paths(self.vault_dir(), period);
        if shard_files.is_empty() {
            return Ok(Vec::new());
        }

        let static_sk = self.static_secret();
        let aad = digest_aad(period);
        let mut latest_by_key: HashMap<String, DigestRecord> = HashMap::new();
        let mut tombstones: HashMap<String, DateTime<Utc>> = HashMap::new();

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
                let Ok(plain) = open_with_aad(&static_sk, self.public_key(), &aad, trimmed) else {
                    continue;
                };
                if let Ok(ctrl) = serde_json::from_slice::<DigestControlRecord>(&plain) {
                    let DigestControlRecord::DigestTombstone {
                        period: tp,
                        period_key,
                        deleted_at,
                    } = ctrl;
                    if tp == period {
                        tombstones
                            .entry(period_key)
                            .and_modify(|prev| {
                                if deleted_at > *prev {
                                    *prev = deleted_at;
                                }
                            })
                            .or_insert(deleted_at);
                    }
                    continue;
                }
                if let Ok(rec) = serde_json::from_slice::<DigestRecord>(&plain) {
                    if rec.period != period || !period.validate_key(&rec.period_key) {
                        continue;
                    }
                    latest_by_key
                        .entry(rec.period_key.clone())
                        .and_modify(|prev| {
                            if rec.updated_at > prev.updated_at
                                || (rec.updated_at == prev.updated_at && rec.id > prev.id)
                            {
                                *prev = rec.clone();
                            }
                        })
                        .or_insert(rec);
                }
            }
            let _ = file.unlock();
        }

        let mut list: Vec<DigestRecord> = latest_by_key
            .into_values()
            .filter(|rec| {
                tombstones
                    .get(&rec.period_key)
                    .map(|deleted_at| rec.updated_at > *deleted_at)
                    .unwrap_or(true)
            })
            .collect();
        list.sort_by(|a, b| b.period_key.cmp(&a.period_key));
        Ok(list)
    }

    pub fn load_all_digests(&self) -> Result<BTreeMap<(DigestPeriod, String), DigestRecord>, VaultError> {
        let mut out = BTreeMap::new();
        for period in DigestPeriod::ALL {
            for rec in self.read_digests_for_period(period)? {
                out.insert((period, rec.period_key.clone()), rec);
            }
        }
        Ok(out)
    }

    pub fn list_digests(&self, period: Option<DigestPeriod>) -> Result<Vec<DigestRecord>, VaultError> {
        match period {
            Some(p) => self.read_digests_for_period(p),
            None => {
                let mut all = Vec::new();
                for p in DigestPeriod::ALL {
                    all.extend(self.read_digests_for_period(p)?);
                }
                all.sort_by(|a, b| {
                    a.period
                        .cmp(&b.period)
                        .then_with(|| b.period_key.cmp(&a.period_key))
                });
                Ok(all)
            }
        }
    }

    pub fn read_digest(
        &self,
        period: DigestPeriod,
        period_key: &str,
    ) -> Result<Option<DigestRecord>, VaultError> {
        if !period.validate_key(period_key) {
            return Err(VaultError::InvalidPeriodKey(format!("{period}:{period_key}")));
        }
        Ok(self
            .read_digests_for_period(period)?
            .into_iter()
            .find(|r| r.period_key == period_key))
    }

    pub fn delete_digest(&self, period: DigestPeriod, period_key: &str) -> Result<bool, VaultError> {
        if !period.validate_key(period_key) {
            return Err(VaultError::InvalidPeriodKey(format!("{period}:{period_key}")));
        }
        let Some(existing) = self.read_digest(period, period_key)? else {
            return Ok(false);
        };
        let cutoff = existing.updated_at.max(Utc::now());
        let ctrl = DigestControlRecord::DigestTombstone {
            period,
            period_key: period_key.to_string(),
            deleted_at: cutoff,
        };
        let plain = Zeroizing::new(serde_json::to_vec(&ctrl)?);
        let aad = digest_aad(period);
        let sealed_line = seal_with_aad(self.public_key(), &aad, &plain)?;
        let file_path = digest_device_shard_path(self.vault_dir(), period, self.device_id());
        append_sealed_line_to_path(&file_path, &sealed_line)?;
        Ok(true)
    }
}

pub fn matches_digest_search(digest: &DigestRecord, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    digest.title.to_lowercase().contains(&q)
        || digest.content.to_lowercase().contains(&q)
        || digest.period_key.to_lowercase().contains(&q)
        || digest.tags.iter().any(|t| t.to_lowercase().contains(&q))
}

/// Computes missing or stale digests in natural bottom-up order (`day` -> `week` -> `month` -> `year`).
/// By default, skips periods that have not yet finished relative to `today`.
pub fn compute_pending_digests(
    days: &BTreeMap<String, Vec<MemoEntry>>,
    digests: &BTreeMap<(DigestPeriod, String), DigestRecord>,
    filter_period: Option<DigestPeriod>,
    include_current: bool,
    today: NaiveDate,
) -> Vec<PendingDigest> {
    // Map each (period, period_key) -> (raw_entry_count, latest_source_ts)
    let mut aggregates: BTreeMap<(DigestPeriod, String), (usize, DateTime<Utc>)> = BTreeMap::new();

    for (day_key, entries) in days {
        if entries.is_empty() {
            continue;
        }
        let Ok(date) = NaiveDate::parse_from_str(day_key, "%Y-%m-%d") else {
            continue;
        };
        let latest_raw = entries
            .iter()
            .map(|e| e.timestamp)
            .max()
            .unwrap_or_else(Utc::now);
        let count = entries.len();

        for period in DigestPeriod::ALL {
            let pkey = period.key_for_date(date);
            aggregates
                .entry((period, pkey))
                .and_modify(|(c, ts)| {
                    *c += count;
                    if latest_raw > *ts {
                        *ts = latest_raw;
                    }
                })
                .or_insert((count, latest_raw));
        }
    }

    // Propagate newer child-digest timestamps upward so editing/refreshing a day digest
    // marks its enclosing week/month (and month -> year) as stale, and works even if raw
    // entries for that day were deleted.
    for ((child_period, child_key), rec) in digests {
        match child_period {
            DigestPeriod::Day => {
                if let Ok(date) = NaiveDate::parse_from_str(child_key, "%Y-%m-%d") {
                    for parent in [DigestPeriod::Week, DigestPeriod::Month, DigestPeriod::Year] {
                        let pkey = parent.key_for_date(date);
                        aggregates
                            .entry((parent, pkey))
                            .and_modify(|(_, ts)| {
                                if rec.updated_at > *ts {
                                    *ts = rec.updated_at;
                                }
                            })
                            .or_insert((0, rec.updated_at));
                    }
                }
            }
            DigestPeriod::Month => {
                if let Some((start, _)) = DigestPeriod::Month.day_range(child_key) {
                    let ykey = DigestPeriod::Year.key_for_date(start);
                    aggregates
                        .entry((DigestPeriod::Year, ykey))
                        .and_modify(|(_, ts)| {
                            if rec.updated_at > *ts {
                                *ts = rec.updated_at;
                            }
                        })
                        .or_insert((0, rec.updated_at));
                }
            }
            DigestPeriod::Week | DigestPeriod::Year => {}
        }
    }

    let mut pending = Vec::new();
    for ((period, period_key), (source_entry_count, source_latest_at)) in aggregates {
        if let Some(fp) = filter_period {
            if fp != period {
                continue;
            }
        }
        if !include_current && !period.is_finished_relative_to(&period_key, today) {
            continue;
        }
        match digests.get(&(period, period_key.clone())) {
            None => pending.push(PendingDigest {
                period,
                period_key,
                reason: PendingDigestReason::Missing,
                source_entry_count,
                source_latest_at,
                existing_updated_at: None,
            }),
            Some(existing) if source_latest_at > existing.updated_at => pending.push(PendingDigest {
                period,
                period_key,
                reason: PendingDigestReason::Stale,
                source_entry_count,
                source_latest_at,
                existing_updated_at: Some(existing.updated_at),
            }),
            Some(_) => {}
        }
    }

    pending
}

/// Builds structured pyramid source material for an external AI to summarize:
/// - `day`: raw entries for that day
/// - `week`: day digests for Mon..=Sun of the ISO week (falling back to raw entries per missing day)
/// - `month`: day digests for all calendar days of the natural month (no cross-month week bleed)
/// - `year`: month digests for 01..=12 of the natural year (falling back to day digests / raw)
pub fn build_period_sources(
    days: &BTreeMap<String, Vec<MemoEntry>>,
    digests: &BTreeMap<(DigestPeriod, String), DigestRecord>,
    period: DigestPeriod,
    period_key: &str,
    include_raw: bool,
) -> Result<PeriodSources, VaultError> {
    let Some((start, end)) = period.day_range(period_key) else {
        return Err(VaultError::InvalidPeriodKey(format!("{period}:{period_key}")));
    };

    let start_day = start.format("%Y-%m-%d").to_string();
    let end_day = end.format("%Y-%m-%d").to_string();

    let mut raw_entry_count = 0usize;
    let mut child_digest_count = 0usize;
    let mut fallback_day_count = 0usize;
    let mut out = String::new();

    match period {
        DigestPeriod::Day => {
            let entries = days.get(&start_day).map(Vec::as_slice).unwrap_or(&[]);
            raw_entry_count = entries.len();
            if entries.is_empty() {
                out.push_str(&format!("# KeyMemo 原始素材 · {period_key}\n\n（该日期暂无记录）\n"));
            } else {
                out.push_str(&Exporter::to_markdown(period_key, entries, include_raw));
            }
        }
        DigestPeriod::Week | DigestPeriod::Month => {
            let label = if period == DigestPeriod::Week { "周" } else { "月" };
            out.push_str(&format!(
                "# KeyMemo {label}整理素材 · {period_key}（{start_day} ~ {end_day}）\n\n"
            ));
            let mut cur = start;
            let mut had_any = false;
            while cur <= end {
                let dk = cur.format("%Y-%m-%d").to_string();
                let day_entries = days.get(&dk).map(Vec::as_slice).unwrap_or(&[]);
                let day_digest = digests.get(&(DigestPeriod::Day, dk.clone()));
                raw_entry_count += day_entries.len();

                if let Some(dg) = day_digest {
                    had_any = true;
                    child_digest_count += 1;
                    out.push_str(&format_child_digest_section(&dk, dg));
                } else if !day_entries.is_empty() {
                    had_any = true;
                    fallback_day_count += 1;
                    out.push_str(&format!("## {dk}（未做日整理，附原始记录）\n\n"));
                    out.push_str(&Exporter::to_markdown(&dk, day_entries, include_raw));
                    out.push('\n');
                }
                cur += Duration::days(1);
            }
            if !had_any {
                out.push_str("（该周期内暂无记录或下层整理）\n");
            }
        }
        DigestPeriod::Year => {
            out.push_str(&format!(
                "# KeyMemo 年整理素材 · {period_key}（{start_day} ~ {end_day}）\n\n"
            ));
            let year = start.year();
            let mut had_any = false;
            for month in 1..=12u32 {
                let mkey = format!("{year:04}-{month:02}");
                let (m_start, m_end) = DigestPeriod::Month.day_range(&mkey).unwrap();
                let mut month_raw = 0usize;
                let mut cur = m_start;
                while cur <= m_end {
                    let dk = cur.format("%Y-%m-%d").to_string();
                    if let Some(v) = days.get(&dk) {
                        month_raw += v.len();
                    }
                    cur += Duration::days(1);
                }
                raw_entry_count += month_raw;

                if let Some(mg) = digests.get(&(DigestPeriod::Month, mkey.clone())) {
                    had_any = true;
                    child_digest_count += 1;
                    out.push_str(&format_child_digest_section(&mkey, mg));
                } else if month_raw > 0 {
                    // Fallback to that month's day digests if present, else raw days
                    had_any = true;
                    out.push_str(&format!("## {mkey}（未做月整理，按日汇总）\n\n"));
                    let mut d = m_start;
                    while d <= m_end {
                        let dk = d.format("%Y-%m-%d").to_string();
                        if let Some(dg) = digests.get(&(DigestPeriod::Day, dk.clone())) {
                            child_digest_count += 1;
                            out.push_str(&format_child_digest_section(&dk, dg));
                        } else if let Some(entries) = days.get(&dk) {
                            if !entries.is_empty() {
                                fallback_day_count += 1;
                                out.push_str(&Exporter::to_markdown(&dk, entries, include_raw));
                                out.push('\n');
                            }
                        }
                        d += Duration::days(1);
                    }
                }
            }
            if !had_any {
                out.push_str("（该年度内暂无记录或下层整理）\n");
            }
        }
    }

    Ok(PeriodSources {
        period,
        period_key: period_key.to_string(),
        start_day,
        end_day,
        raw_entry_count,
        child_digest_count,
        fallback_day_count,
        markdown: out,
    })
}

fn format_child_digest_section(key: &str, dg: &DigestRecord) -> String {
    let mut s = String::new();
    if dg.title.is_empty() {
        s.push_str(&format!("## {key}\n\n"));
    } else {
        s.push_str(&format!("## {key} · {}\n\n", dg.title));
    }
    if !dg.tags.is_empty() {
        let tag_str = dg
            .tags
            .iter()
            .map(|t| format!("#{t}"))
            .collect::<Vec<_>>()
            .join(" ");
        s.push_str(&format!("标签：{tag_str}\n\n"));
    }
    s.push_str(dg.content.trim());
    s.push_str("\n\n---\n\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::{init_vault_with_device, KdfParams};
    use tempfile::TempDir;

    fn make_entry_at(day_key: &str, ts: DateTime<Utc>, text: &str) -> MemoEntry {
        MemoEntry {
            id: Uuid::new_v4(),
            timestamp: ts,
            day_key: day_key.to_string(),
            app_name: "Notes".to_string(),
            app_bundle_id: "com.apple.Notes".to_string(),
            window_title: Some("Draft".to_string()),
            context_url: None,
            edited_text: text.to_string(),
            raw_text: text.to_string(),
            had_edits: false,
            flush_reason: "enter".to_string(),
        }
    }

    #[test]
    fn period_key_validation_and_iso_week_cross_year() {
        assert!(DigestPeriod::Day.validate_key("2026-12-31"));
        assert!(!DigestPeriod::Day.validate_key("2026-02-30"));
        assert!(DigestPeriod::Week.validate_key("2026-W53"));
        assert!(!DigestPeriod::Week.validate_key("2025-W53")); // 2025 has 52 ISO weeks
        assert!(DigestPeriod::Month.validate_key("2026-12"));
        assert!(!DigestPeriod::Month.validate_key("2026-13"));
        assert!(DigestPeriod::Year.validate_key("2026"));

        // 2026-12-31 is Thursday -> ISO week 2026-W53 (Mon 2026-12-28 .. Sun 2027-01-03)
        let d = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        assert_eq!(DigestPeriod::Week.key_for_date(d), "2026-W53");
        let (mon, sun) = DigestPeriod::Week.day_range("2026-W53").unwrap();
        assert_eq!(mon, NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
        assert_eq!(sun, NaiveDate::from_ymd_opt(2027, 1, 3).unwrap());

        // Month 2026-12 must stay strictly 2026-12-01..2026-12-31 (no bleed into Jan 2027)
        let (m_start, m_end) = DigestPeriod::Month.day_range("2026-12").unwrap();
        assert_eq!(m_start, NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        assert_eq!(m_end, NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
    }

    #[test]
    fn digest_roundtrip_update_tombstone_and_passphrase_rotation() {
        let dir = TempDir::new().unwrap();
        let (writer, reader) =
            init_vault_with_device(dir.path(), "pw1", "dev-a", KdfParams::fast_for_tests())
                .unwrap();

        // Write day digest with public-key-only writer
        let mut d1 = DigestRecord::new(
            DigestPeriod::Day,
            "2026-12-23",
            "初版标题",
            "第一版整理内容",
            vec!["#架构".into(), "开发".into(), "架构".into()],
            Some("cli".into()),
        );
        writer.save_digest(&d1).unwrap();

        let loaded = reader
            .read_digest(DigestPeriod::Day, "2026-12-23")
            .unwrap()
            .unwrap();
        assert_eq!(loaded.title, "初版标题");
        assert_eq!(loaded.tags, vec!["架构", "开发"]);

        // Newer version from a second device shard overrides older version
        let writer_b = VaultWriter::open_with_device(dir.path(), "dev-b").unwrap();
        d1.id = Uuid::new_v4();
        d1.title = "修订版标题".to_string();
        d1.content = "第二版更完整".to_string();
        d1.updated_at = loaded.updated_at + Duration::seconds(5);
        writer_b.save_digest(&d1).unwrap();

        let updated = reader
            .read_digest(DigestPeriod::Day, "2026-12-23")
            .unwrap()
            .unwrap();
        assert_eq!(updated.title, "修订版标题");
        assert_eq!(updated.content, "第二版更完整");

        // Rotate passphrase: digests remain readable without re-encryption
        VaultReader::change_passphrase_with_params(
            dir.path(),
            "pw1",
            "pw2",
            KdfParams::fast_for_tests(),
        )
        .unwrap();
        let reader2 = VaultReader::unlock_with_device(dir.path(), "pw2", "dev-a").unwrap();
        assert_eq!(
            reader2
                .read_digest(DigestPeriod::Day, "2026-12-23")
                .unwrap()
                .unwrap()
                .title,
            "修订版标题"
        );

        // Tombstone delete
        assert!(reader2
            .delete_digest(DigestPeriod::Day, "2026-12-23")
            .unwrap());
        assert!(reader2
            .read_digest(DigestPeriod::Day, "2026-12-23")
            .unwrap()
            .is_none());

        // Re-saving a newer version after tombstone resurrects cleanly
        let mut d_resave = DigestRecord::new(
            DigestPeriod::Day,
            "2026-12-23",
            "重写版",
            "删除后重新整理",
            vec![],
            None,
        );
        d_resave.updated_at = updated.updated_at + Duration::seconds(2);
        writer_b.save_digest(&d_resave).unwrap();
        assert_eq!(
            reader2
                .read_digest(DigestPeriod::Day, "2026-12-23")
                .unwrap()
                .unwrap()
                .title,
            "重写版"
        );

        // Missing vault.meta when only vault/digests/*.kmv2 exists must still be flagged corrupt
        let meta_path = dir.path().join(crate::crypto::VAULT_META_FILE);
        let moved_meta = dir.path().join("vault.meta.bak");
        fs::rename(&meta_path, &moved_meta).unwrap();
        assert_eq!(
            crate::crypto::inspect_vault_state(dir.path()),
            crate::crypto::VaultInitState::CorruptMissingMeta
        );
        fs::rename(&moved_meta, &meta_path).unwrap();
    }

    #[test]
    fn pending_and_pyramid_sources_handle_missing_stale_and_month_boundary() {
        let t_dec23 = DateTime::parse_from_rfc3339("2026-12-23T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let t_dec31 = DateTime::parse_from_rfc3339("2026-12-31T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let t_jan01 = DateTime::parse_from_rfc3339("2027-01-01T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        let mut days: BTreeMap<String, Vec<MemoEntry>> = BTreeMap::new();
        days.insert(
            "2026-12-23".into(),
            vec![make_entry_at("2026-12-23", t_dec23, "完成了第一阶段")],
        );
        days.insert(
            "2026-12-31".into(),
            vec![make_entry_at("2026-12-31", t_dec31, "年末收尾")],
        );
        days.insert(
            "2027-01-01".into(),
            vec![make_entry_at("2027-01-01", t_jan01, "新年第一天")],
        );

        let mut digests: BTreeMap<(DigestPeriod, String), DigestRecord> = BTreeMap::new();
        let mut dg_dec23 = DigestRecord::new(
            DigestPeriod::Day,
            "2026-12-23",
            "阶段收口",
            "核心进展总结",
            vec![],
            None,
        );
        dg_dec23.updated_at = t_dec23 + Duration::hours(2);
        digests.insert((DigestPeriod::Day, "2026-12-23".into()), dg_dec23);

        // On 2027-01-02:
        // - 2026-12-23 day digest is up-to-date (not pending)
        // - 2026-12-31 & 2027-01-01 day digests are Missing
        // - 2026-W52 finished (Dec 21..27), 2026-W53 NOT finished yet (ends Jan 3)
        // - 2026-12 month & 2026 year finished -> Missing
        let today = NaiveDate::from_ymd_opt(2027, 1, 2).unwrap();
        let pending = compute_pending_digests(&days, &digests, None, false, today);
        let keys: Vec<(DigestPeriod, &str, PendingDigestReason)> = pending
            .iter()
            .map(|p| (p.period, p.period_key.as_str(), p.reason))
            .collect();
        assert!(keys.contains(&(DigestPeriod::Day, "2026-12-31", PendingDigestReason::Missing)));
        assert!(keys.contains(&(DigestPeriod::Day, "2027-01-01", PendingDigestReason::Missing)));
        assert!(!keys.iter().any(|(p, k, _)| *p == DigestPeriod::Day && *k == "2026-12-23"));
        assert!(keys.contains(&(DigestPeriod::Week, "2026-W52", PendingDigestReason::Missing)));
        assert!(!keys.iter().any(|(p, k, _)| *p == DigestPeriod::Week && *k == "2026-W53"));
        assert!(keys.contains(&(DigestPeriod::Month, "2026-12", PendingDigestReason::Missing)));
        assert!(keys.contains(&(DigestPeriod::Year, "2026", PendingDigestReason::Missing)));

        // Month 2026-12 sources uses Dec 23 day digest + Dec 31 raw fallback, and MUST NOT include Jan 1
        let m_src = build_period_sources(&days, &digests, DigestPeriod::Month, "2026-12", false).unwrap();
        assert_eq!(m_src.child_digest_count, 1);
        assert_eq!(m_src.fallback_day_count, 1);
        assert!(m_src.markdown.contains("核心进展总结"));
        assert!(m_src.markdown.contains("年末收尾"));
        assert!(!m_src.markdown.contains("新年第一天"));

        // Adding a newer entry to 2026-12-23 turns its digest Stale
        days.get_mut("2026-12-23").unwrap().push(make_entry_at(
            "2026-12-23",
            t_dec23 + Duration::hours(5),
            "补记一条晚间想法",
        ));
        let pending2 = compute_pending_digests(&days, &digests, Some(DigestPeriod::Day), false, today);
        assert!(pending2.iter().any(|p| p.period_key == "2026-12-23" && p.reason == PendingDigestReason::Stale));
    }
}
