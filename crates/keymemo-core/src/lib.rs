pub mod candidate;
pub mod capture;
pub mod crypto;
pub mod digest;
pub mod editor;
pub mod engine;
pub mod export;
pub mod models;
pub mod pinyin_match;

pub use candidate::{CandidateItem, CandidateParser, CandidateSnapshot, Point, RawAxNode, Rect};
pub use capture::{
    create_platform_capture, CaptureBackend, CaptureCallbacks, CaptureStatus, ImeAdapterRegistry,
    ImeCandidateAdapter, PermissionState, WeTypeAdapter,
};
pub use crypto::{
    init_vault, init_vault_with_device, init_vault_with_params, inspect_vault_state,
    list_day_keys_in_dir, matches_search, summarize_day, KdfParams, VaultError, VaultInitState,
    VaultMeta, VaultReader, VaultWriter, VAULT_FILE_EXT, VAULT_META_FILE,
};
pub use digest::{
    build_period_sources, compute_pending_digests, digests_dir_signature, matches_digest_search,
    DigestPeriod, DigestRecord, PendingDigest, PendingDigestReason, PeriodSources, DIGESTS_SUBDIR,
};
pub use editor::{is_low_value_noise_line, FlushedLine, LineEditor};
pub use engine::{
    is_focus_changing_key, is_self_app, is_system_auth_app, EngineEnvironment, EngineStats,
    InputStateMachine, KeyCode, KeyInputEvent, OutputSink, TimerKind,
};
pub use export::Exporter;
pub use models::{
    default_excluded_apps, default_excluded_title_keywords, generate_device_id, is_valid_day_key,
    local_day_key, sanitize_context_url, sanitize_device_id, sanitize_window_title, DaySummary,
    ExcludedAppRule, KeyMemoConfig, KeyMemoPaths, MemoEntry,
};
pub use pinyin_match::PinyinMatcher;
