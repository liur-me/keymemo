use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoEntry {
    pub id: Uuid,
    pub timestamp: DateTime<Utc>,
    /// Local calendar date `YYYY-MM-DD`
    pub day_key: String,
    pub app_name: String,
    #[serde(default)]
    pub app_bundle_id: String,
    /// Optional focused window / chat / tab title captured via Accessibility (zero screenshots).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_title: Option<String>,
    /// Optional sanitized HTTP(S) host+path (query strings, fragments, and credentials stripped).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_url: Option<String>,
    pub edited_text: String,
    pub raw_text: String,
    pub had_edits: bool,
    /// enter / pause / app_switch / window_switch / manual / stop / sleep / pause_toggle
    pub flush_reason: String,
}

impl MemoEntry {
    pub fn new(
        app_name: impl Into<String>,
        app_bundle_id: impl Into<String>,
        edited_text: impl Into<String>,
        raw_text: impl Into<String>,
        had_edits: bool,
        flush_reason: impl Into<String>,
    ) -> Self {
        let now_utc = Utc::now();
        let day_key = local_day_key(now_utc);
        Self {
            id: Uuid::new_v4(),
            timestamp: now_utc,
            day_key,
            app_name: app_name.into(),
            app_bundle_id: app_bundle_id.into(),
            window_title: None,
            context_url: None,
            edited_text: edited_text.into(),
            raw_text: raw_text.into(),
            had_edits,
            flush_reason: flush_reason.into(),
        }
    }

    pub fn with_context(
        mut self,
        window_title: Option<String>,
        context_url: Option<String>,
    ) -> Self {
        self.window_title = window_title.and_then(|t| sanitize_window_title(&t));
        self.context_url = context_url.and_then(|u| sanitize_context_url(&u));
        self
    }

    pub fn local_time_hms(&self) -> String {
        self.timestamp
            .with_timezone(&Local)
            .format("%H:%M:%S")
            .to_string()
    }
}

pub fn local_day_key(ts: DateTime<Utc>) -> String {
    ts.with_timezone(&Local).format("%Y-%m-%d").to_string()
}

pub fn is_valid_day_key(day_key: &str) -> bool {
    let b = day_key.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[0..4].iter().all(|c| c.is_ascii_digit())
        && b[5..7].iter().all(|c| c.is_ascii_digit())
        && b[8..10].iter().all(|c| c.is_ascii_digit())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySummary {
    pub day_key: String,
    pub entry_count: usize,
    pub char_count: usize,
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcludedAppRule {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
}

impl ExcludedAppRule {
    pub fn new(name: impl Into<String>, bundle_id: Option<String>) -> Self {
        let name = name.into();
        let bundle_id = bundle_id.and_then(|b| {
            let trimmed = b.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        });
        let id = bundle_id
            .clone()
            .unwrap_or_else(|| name.to_lowercase());
        Self {
            id,
            name,
            bundle_id,
        }
    }

    pub fn matches(&self, bundle_id: &str, app_name: &str) -> bool {
        if let Some(rule_bid) = &self.bundle_id {
            if !rule_bid.is_empty()
                && !bundle_id.is_empty()
                && rule_bid.eq_ignore_ascii_case(bundle_id)
            {
                return true;
            }
        }
        if !self.name.is_empty()
            && !app_name.is_empty()
            && self.name.eq_ignore_ascii_case(app_name)
        {
            return true;
        }
        false
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyMemoConfig {
    #[serde(default)]
    pub include_paste_content: bool,
    #[serde(default = "default_excluded_apps")]
    pub excluded_apps: Vec<ExcludedAppRule>,
    /// Case-insensitive substrings in window titles that skip capture (e.g. Incognito, 2FA, payment).
    #[serde(default = "default_excluded_title_keywords")]
    pub excluded_title_keywords: Vec<String>,
    #[serde(default = "default_idle_flush_secs")]
    pub idle_flush_secs: f64,
    #[serde(default = "default_true")]
    pub autostart_enabled: bool,
    #[serde(default = "default_auto_lock_minutes")]
    pub auto_lock_minutes: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_vault_dir: Option<String>,
    /// Anonymous random 8-hex shard ID per device so multi-device cloud sync never conflicts.
    #[serde(default)]
    pub device_id: String,
}

fn default_true() -> bool {
    true
}

fn default_idle_flush_secs() -> f64 {
    7.0
}

fn default_auto_lock_minutes() -> u32 {
    5
}

pub fn generate_device_id() -> String {
    let raw = Uuid::new_v4().simple().to_string();
    raw[..8].to_string()
}

pub fn sanitize_device_id(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(16)
        .collect::<String>()
        .to_ascii_lowercase();
    if cleaned.len() >= 2 {
        cleaned
    } else {
        "local".to_string()
    }
}

pub fn sanitize_window_title(raw: &str) -> Option<String> {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut chars = trimmed.chars();
    let truncated: String = chars.by_ref().take(140).collect();
    if chars.next().is_some() {
        Some(format!("{truncated}…"))
    } else {
        Some(truncated)
    }
}

/// Sanitizes an HTTP(S) URL by keeping only `scheme://host[:port][/path]`, stripping
/// query parameters, fragments, credentials (`user:pass@`), and rejecting non-HTTP(S) schemes.
pub fn sanitize_context_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    let scheme_len = if lower.starts_with("https://") {
        8
    } else if lower.starts_with("http://") {
        7
    } else {
        return None;
    };
    let scheme = &lower[..scheme_len];
    let rest = &trimmed[scheme_len..];
    let without_query = rest.split(['?', '#']).next().unwrap_or("");
    if without_query.is_empty() {
        return None;
    }
    let (authority, path) = match without_query.find('/') {
        Some(idx) => (&without_query[..idx], &without_query[idx..]),
        None => (without_query, ""),
    };
    // Strip optional userinfo (`user:pass@host`)
    let host = authority.rsplit('@').next().unwrap_or("").trim();
    if host.is_empty() {
        return None;
    }
    let clean_path = if path == "/" { "" } else { path };
    let full = format!("{scheme}{host}{clean_path}");
    let mut chars = full.chars();
    let truncated: String = chars.by_ref().take(160).collect();
    if chars.next().is_some() {
        Some(format!("{truncated}…"))
    } else {
        Some(truncated)
    }
}

pub fn default_excluded_title_keywords() -> Vec<String> {
    vec![
        "无痕".to_string(),
        "隐私浏览".to_string(),
        "incognito".to_string(),
        "inprivate".to_string(),
        "private browsing".to_string(),
        "password".to_string(),
        "passkey".to_string(),
        "2fa".to_string(),
        "收银台".to_string(),
        "网银".to_string(),
    ]
}

pub fn default_excluded_apps() -> Vec<ExcludedAppRule> {
    vec![
        ExcludedAppRule::new("1Password", Some("com.1password.1password".into())),
        ExcludedAppRule::new("1Password 7", Some("com.agilebits.onepassword7".into())),
        ExcludedAppRule::new("密码", Some("com.apple.Passwords".into())),
        ExcludedAppRule::new("Passwords", Some("com.apple.Passwords".into())),
        ExcludedAppRule::new("钥匙串访问", Some("com.apple.keychainaccess".into())),
        ExcludedAppRule::new("Keychain Access", Some("com.apple.keychainaccess".into())),
        ExcludedAppRule::new("Bitwarden", Some("com.bitwarden.desktop".into())),
        ExcludedAppRule::new("LastPass", Some("com.lastpass.LastPass".into())),
        ExcludedAppRule::new("KeePassXC", Some("org.keepassxc.keepassxc".into())),
    ]
}

impl Default for KeyMemoConfig {
    fn default() -> Self {
        Self {
            include_paste_content: false,
            excluded_apps: default_excluded_apps(),
            excluded_title_keywords: default_excluded_title_keywords(),
            idle_flush_secs: default_idle_flush_secs(),
            autostart_enabled: true,
            auto_lock_minutes: default_auto_lock_minutes(),
            custom_vault_dir: None,
            device_id: generate_device_id(),
        }
    }
}

impl KeyMemoConfig {
    pub fn is_app_excluded(&self, bundle_id: &str, app_name: &str) -> bool {
        self.excluded_apps
            .iter()
            .any(|rule| rule.matches(bundle_id, app_name))
    }

    pub fn is_title_excluded(&self, title: &str) -> bool {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return false;
        }
        let lower = trimmed.to_lowercase();
        self.excluded_title_keywords.iter().any(|kw| {
            let k = kw.trim().to_lowercase();
            !k.is_empty() && lower.contains(&k)
        })
    }

    pub fn load_or_default(path: &Path) -> Self {
        let loaded = std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok());
        match loaded {
            Some(mut cfg) => {
                if cfg.device_id.trim().is_empty() {
                    cfg.device_id = generate_device_id();
                    let _ = cfg.save(path);
                }
                cfg
            }
            None => {
                let cfg = Self::default();
                let _ = cfg.save(path);
                cfg
            }
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json.as_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

pub struct KeyMemoPaths;

impl KeyMemoPaths {
    /// Cross-platform default app data directory:
    /// - macOS: `~/Library/Application Support/KeyMemo`
    /// - Windows: `%APPDATA%\KeyMemo`
    /// - Linux: `~/.local/share/keymemo`
    pub fn app_data_dir() -> PathBuf {
        #[cfg(target_os = "macos")]
        {
            if let Some(base) = directories::BaseDirs::new() {
                return base.data_dir().join("KeyMemo");
            }
        }
        if let Some(proj) = directories::ProjectDirs::from("dev", "keymemo", "KeyMemo") {
            return proj.data_local_dir().to_path_buf();
        }
        PathBuf::from(".keymemo")
    }

    pub fn default_vault_dir() -> PathBuf {
        Self::app_data_dir().join("vault")
    }

    pub fn config_file() -> PathBuf {
        Self::app_data_dir().join("config.json")
    }

    pub fn resolve_vault_dir(config: &KeyMemoConfig) -> PathBuf {
        if let Some(custom) = &config.custom_vault_dir {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
        Self::default_vault_dir()
    }
}
