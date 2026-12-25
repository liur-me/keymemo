use crate::candidate::{CandidateSnapshot, Point};
use crate::editor::{FlushedLine, LineEditor};
use crate::models::KeyMemoConfig;
use crate::pinyin_match::PinyinMatcher;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimerKind {
    Rollover,
    PunctCommit,
    PendingEnglish,
    PostCommit,
    IdleFlush,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCode {
    Return,
    Space,
    Backspace,
    ForwardDelete,
    Escape,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Digit(u8),
    /// Keys that may page-turn a candidate window (`-`, `=`, `[`, `]`, `,`, `.`)
    PageTurnOrPunct,
    LetterA,
    LetterX,
    LetterV,
    LetterZ,
    Other(u16),
}

impl KeyCode {
    pub fn from_macos_keycode(code: u16) -> Self {
        match code {
            36 | 76 => KeyCode::Return,
            49 => KeyCode::Space,
            51 => KeyCode::Backspace,
            117 => KeyCode::ForwardDelete,
            53 => KeyCode::Escape,
            48 => KeyCode::Tab,
            123 => KeyCode::Left,
            124 => KeyCode::Right,
            125 => KeyCode::Down,
            126 => KeyCode::Up,
            18 | 83 => KeyCode::Digit(1),
            19 | 84 => KeyCode::Digit(2),
            20 | 85 => KeyCode::Digit(3),
            21 | 86 => KeyCode::Digit(4),
            23 | 87 => KeyCode::Digit(5),
            22 | 88 => KeyCode::Digit(6),
            26 | 89 => KeyCode::Digit(7),
            28 | 91 => KeyCode::Digit(8),
            25 | 92 => KeyCode::Digit(9),
            27 | 24 | 33 | 30 | 43 | 47 => KeyCode::PageTurnOrPunct,
            0 => KeyCode::LetterA,
            6 => KeyCode::LetterZ,
            7 => KeyCode::LetterX,
            9 => KeyCode::LetterV,
            other => KeyCode::Other(other),
        }
    }
}

#[derive(Debug, Clone)]
pub struct KeyInputEvent {
    pub key: KeyCode,
    pub chars: String,
    pub is_shift: bool,
    /// Command on macOS, Ctrl on Windows/Linux (primary shortcut modifier)
    pub is_primary_mod: bool,
    pub is_ctrl: bool,
    /// Option on macOS, Alt on Windows/Linux
    pub is_alt: bool,
}

impl KeyInputEvent {
    pub fn simple(key: KeyCode, chars: impl Into<String>) -> Self {
        Self {
            key,
            chars: chars.into(),
            is_shift: false,
            is_primary_mod: false,
            is_ctrl: false,
            is_alt: false,
        }
    }
}

pub trait OutputSink {
    fn on_commit(&mut self, _app_name: &str, _text: &str, _source: &str) {}
    fn on_edit(&mut self, _app_name: &str, _kind: &str, _deleted: &str, _edited_line: &str) {}
    fn on_line_flushed(&mut self, line: FlushedLine);
    fn on_secure_input_changed(&mut self, _active: bool) {}
    fn on_debug(&mut self, _message: &str) {}
}

pub trait EngineEnvironment {
    fn now(&self) -> f64;
    fn is_secure_input_enabled(&self) -> bool;
    fn is_cjk_ime_active(&self) -> bool;
    fn frontmost_app_name(&self) -> String;
    fn frontmost_app_bundle_id(&self) -> String;
    fn frontmost_window_title(&self) -> Option<String> {
        None
    }
    fn frontmost_context_url(&self) -> Option<String> {
        None
    }
    fn clipboard_string(&self) -> Option<String>;

    fn read_candidate_snapshot_sync(&mut self) -> Option<CandidateSnapshot>;
    fn resolve_candidate_snapshot_for_key(&mut self) -> Option<CandidateSnapshot>;
    fn consume_active_snapshot(&mut self);

    fn schedule(&mut self, kind: TimerKind, delay_secs: f64);
    fn cancel(&mut self, kind: TimerKind);
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EngineStats {
    pub cn_space: usize,
    pub cn_digit: usize,
    pub cn_punct: usize,
    pub cn_click: usize,
    pub rollover_fixed: usize,
    pub special_slot_deduped: usize,
    pub en_commits: usize,
    pub enter_raw_commits: usize,
    pub cancels: usize,
    pub edits: usize,
    pub secure_skips: usize,
    pub blacklist_skips: usize,
}

struct PendingRolloverCommit {
    target_index: usize,
    is_digit: bool,
    source_label: String,
    composing_raw: String,
    best_snapshot: CandidateSnapshot,
    initial_summary: String,
    recent_snapshots: Vec<CandidateSnapshot>,
}

struct PendingPunctCommit {
    pre_snapshot: CandidateSnapshot,
    highlight_index: usize,
    typed_char: String,
    composing_raw: String,
    can_be_page_turn: bool,
    recent_snapshots: Vec<CandidateSnapshot>,
}

struct LastDigitCommit {
    text: String,
    pinyin: String,
    timestamp: f64,
}

/// Unconditionally excludes KeyMemo itself so unlocking / setting master password
/// can NEVER be recorded into the vault, regardless of user blacklist edits.
pub fn is_self_app(bundle_id: &str, app_name: &str) -> bool {
    bundle_id.eq_ignore_ascii_case("dev.keymemo.desktop")
        || bundle_id.eq_ignore_ascii_case("dev.keymemo.app")
        || app_name.eq_ignore_ascii_case("KeyMemo")
        || app_name.eq_ignore_ascii_case("keymemo-desktop")
}

/// Unconditionally excludes OS-level authentication dialogs (keychain / Touch ID /
/// admin password overlays) that may appear as non-activating panels.
pub fn is_system_auth_app(bundle_id: &str, app_name: &str) -> bool {
    bundle_id.eq_ignore_ascii_case("com.apple.SecurityAgent")
        || bundle_id.eq_ignore_ascii_case("com.apple.CoreAuthUI")
        || bundle_id.eq_ignore_ascii_case("com.apple.LocalAuthentication.UIAgent")
        || app_name.eq_ignore_ascii_case("SecurityAgent")
        || app_name.eq_ignore_ascii_case("CoreAuthUI")
}

/// Returns true if a key event can move keyboard focus between fields, tabs,
/// windows, or non-activating floating panels (e.g., Tab, Esc, Return, ⌘Tab, ⌥Space).
pub fn is_focus_changing_key(event: &KeyInputEvent) -> bool {
    event.is_primary_mod
        || event.is_ctrl
        || event.is_alt
        || matches!(event.key, KeyCode::Tab | KeyCode::Escape | KeyCode::Return)
}

pub fn cn_punct_for(s: &str) -> Option<&'static str> {
    match s {
        "," => Some("，"),
        "." => Some("。"),
        "?" => Some("？"),
        "!" => Some("！"),
        ";" => Some("；"),
        ":" => Some("："),
        "(" => Some("（"),
        ")" => Some("）"),
        "<" => Some("《"),
        ">" => Some("》"),
        "\\" => Some("、"),
        _ => None,
    }
}

pub struct InputStateMachine {
    pub editor: LineEditor,
    pub is_paused: bool,
    pub include_paste: bool,
    pub idle_flush_secs: f64,
    pub debug_enabled: bool,
    pub config: KeyMemoConfig,
    pub stats: EngineStats,

    is_composing: bool,
    composing_raw: String,
    highlight_index: usize,
    last_first_candidate: String,
    last_composing_letter_time: f64,
    last_commit_was_chinese: bool,
    recent_composition_snapshots: Vec<CandidateSnapshot>,

    last_digit_commit: Option<LastDigitCommit>,
    pending_rollover: Option<PendingRolloverCommit>,
    pending_punct: Option<PendingPunctCommit>,
    pending_english: String,
    secure_warning_shown: bool,
}

impl InputStateMachine {
    pub fn new(config: KeyMemoConfig) -> Self {
        let include_paste = config.include_paste_content;
        let idle_flush_secs = config.idle_flush_secs.clamp(1.0, 30.0);
        Self {
            editor: LineEditor::new(),
            is_paused: false,
            include_paste,
            idle_flush_secs,
            debug_enabled: false,
            config,
            stats: EngineStats::default(),
            is_composing: false,
            composing_raw: String::new(),
            highlight_index: 1,
            last_first_candidate: String::new(),
            last_composing_letter_time: 0.0,
            last_commit_was_chinese: false,
            recent_composition_snapshots: Vec::new(),
            last_digit_commit: None,
            pending_rollover: None,
            pending_punct: None,
            pending_english: String::new(),
            secure_warning_shown: false,
        }
    }

    pub fn apply_config(&mut self, config: KeyMemoConfig) {
        self.include_paste = config.include_paste_content;
        self.idle_flush_secs = config.idle_flush_secs.clamp(1.0, 30.0);
        self.config = config;
    }

    fn record_composition_snapshot(&mut self, snap: &CandidateSnapshot) {
        let summary = snap.summary();
        let should_push = self
            .recent_composition_snapshots
            .last()
            .map(|last| last.summary() != summary)
            .unwrap_or(true);
        if should_push {
            self.recent_composition_snapshots.push(snap.clone());
            if self.recent_composition_snapshots.len() > 6 {
                self.recent_composition_snapshots.remove(0);
            }
        }
    }

    fn reset_composition_state(&mut self, env: &mut dyn EngineEnvironment) {
        self.composing_raw.clear();
        self.is_composing = false;
        self.highlight_index = 1;
        self.last_first_candidate.clear();
        self.recent_composition_snapshots.clear();
        env.consume_active_snapshot();
    }

    fn deduplicate_special_digit_slot_if_needed(
        &mut self,
        chosen: &str,
        current_pinyin: &str,
        now: f64,
        sink: &mut dyn OutputSink,
    ) -> String {
        let prev = self.last_digit_commit.take();
        let Some(prev) = prev else {
            return chosen.to_string();
        };
        if now - prev.timestamp < 2.5
            && !prev.text.is_empty()
            && !prev.pinyin.is_empty()
            && !current_pinyin.is_empty()
            && chosen.starts_with(&prev.text)
            && chosen.len() > prev.text.len()
            && !PinyinMatcher::covers(chosen, current_pinyin)
        {
            let combined = format!("{}{}", prev.pinyin, current_pinyin);
            if PinyinMatcher::covers(chosen, &combined) {
                self.stats.special_slot_deduped += 1;
                let suffix = chosen[prev.text.len()..].to_string();
                if self.debug_enabled {
                    sink.on_debug(&format!(
                        "[DEDUP] special slot prev=\"{}\"({}) + \"{}\" -> \"{}\"",
                        prev.text, prev.pinyin, current_pinyin, suffix
                    ));
                }
                return suffix;
            }
        }
        chosen.to_string()
    }

    fn emit_commit(
        &mut self,
        text: &str,
        source: &str,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        if text.is_empty() {
            return;
        }
        let app_name = env.frontmost_app_name();
        let bundle_id = env.frontmost_app_bundle_id();
        let window_title = env.frontmost_window_title();
        let context_url = env.frontmost_context_url();
        if let Some(switched) = self.editor.switch_context_if_needed(
            &app_name,
            &bundle_id,
            window_title.as_deref(),
            context_url.as_deref(),
        ) {
            sink.on_line_flushed(switched);
        }
        if text == "\n" {
            if let Some(flushed) = self.editor.flush("enter", &app_name, &bundle_id) {
                sink.on_line_flushed(flushed);
            }
            return;
        }
        self.editor.insert(text);
        sink.on_commit(&app_name, text, source);
    }

    fn emit_edit(
        &mut self,
        kind: &str,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        let app_name = env.frontmost_app_name();
        let bundle_id = env.frontmost_app_bundle_id();
        let window_title = env.frontmost_window_title();
        let context_url = env.frontmost_context_url();
        if let Some(switched) = self.editor.switch_context_if_needed(
            &app_name,
            &bundle_id,
            window_title.as_deref(),
            context_url.as_deref(),
        ) {
            sink.on_line_flushed(switched);
        }
        let (deleted, _) = self.editor.backspace(kind);
        let edited = self.editor.edited_string();
        sink.on_edit(&app_name, kind, &deleted, &edited);
    }

    fn emit_edit_shortcut(
        &mut self,
        name: &str,
        extra_text: Option<&str>,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        let app_name = env.frontmost_app_name();
        let bundle_id = env.frontmost_app_bundle_id();
        let window_title = env.frontmost_window_title();
        let context_url = env.frontmost_context_url();
        if let Some(switched) = self.editor.switch_context_if_needed(
            &app_name,
            &bundle_id,
            window_title.as_deref(),
            context_url.as_deref(),
        ) {
            sink.on_line_flushed(switched);
        }
        if let Some(pasted) = extra_text {
            if !pasted.is_empty() {
                self.emit_commit(pasted, "edit_paste", env, sink);
                return;
            }
        }
        self.editor.append_marker(&format!("[{name}]"));
        let edited = self.editor.edited_string();
        sink.on_edit(&app_name, name, "", &edited);
    }

    pub fn handle_snapshot_update(
        &mut self,
        snap: Option<CandidateSnapshot>,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        if self.is_paused {
            return;
        }

        if let Some(pending) = self.pending_rollover.as_mut() {
            if let Some(snap) = snap {
                if snap.summary() != pending.best_snapshot.summary() {
                    if self.debug_enabled {
                        sink.on_debug(&format!("[ROLLOVER] updated frame: {}", snap.summary()));
                    }
                    pending.best_snapshot = snap;
                }
            }
            return;
        }

        if let Some(snap) = snap {
            if !self.pending_english.is_empty() {
                env.cancel(TimerKind::PendingEnglish);
                self.composing_raw.push_str(&self.pending_english);
                self.last_composing_letter_time = env.now();
                self.pending_english.clear();
            }
            self.is_composing = true;
            self.record_composition_snapshot(&snap);
            let first = snap
                .items
                .first()
                .map(|i| i.text.as_str())
                .unwrap_or("");
            if first != self.last_first_candidate {
                self.highlight_index = 1;
                self.last_first_candidate = first.to_string();
            }
        }
    }

    pub fn handle_timer(
        &mut self,
        kind: TimerKind,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        match kind {
            TimerKind::Rollover => self.flush_pending_rollover(true, env, sink),
            TimerKind::PunctCommit => self.resolve_pending_punct(false, env, sink),
            TimerKind::PendingEnglish => {
                if let Some(snap) = env.read_candidate_snapshot_sync() {
                    self.handle_snapshot_update(Some(snap), env, sink);
                } else {
                    self.flush_pending_english_now(env, sink);
                }
            }
            TimerKind::PostCommit => {
                if self.pending_rollover.is_some() {
                    return;
                }
                if let Some(snap) = env.read_candidate_snapshot_sync() {
                    self.is_composing = true;
                    self.highlight_index = 1;
                    self.last_first_candidate = snap
                        .items
                        .first()
                        .map(|i| i.text.clone())
                        .unwrap_or_default();
                    self.record_composition_snapshot(&snap);
                } else {
                    self.reset_composition_state(env);
                }
            }
            TimerKind::IdleFlush => {
                let app_name = env.frontmost_app_name();
                let bundle_id = env.frontmost_app_bundle_id();
                if let Some(flushed) = self.editor.flush("pause", &app_name, &bundle_id) {
                    sink.on_line_flushed(flushed);
                }
            }
        }
    }

    pub fn flush_pending_rollover(
        &mut self,
        allow_sync_read: bool,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        let Some(mut pending) = self.pending_rollover.take() else {
            return;
        };
        env.cancel(TimerKind::Rollover);

        if allow_sync_read {
            if let Some(live) = env.read_candidate_snapshot_sync() {
                if live.summary() != pending.best_snapshot.summary() {
                    pending.best_snapshot = live;
                }
            }
        }

        let snap = &pending.best_snapshot;
        let idx = pending.target_index.clamp(1, snap.items.len().max(1));
        let mut chosen = snap
            .text_for_index(idx)
            .or_else(|| snap.items.first().map(|i| i.text.as_str()))
            .unwrap_or("")
            .to_string();

        if snap.summary() != pending.initial_summary {
            self.stats.rollover_fixed += 1;
        }
        if !pending.is_digit
            && !pending.composing_raw.is_empty()
            && !PinyinMatcher::covers(&chosen, &pending.composing_raw)
        {
            if let Some(recovered) = PinyinMatcher::recover_from_history(
                &chosen,
                &pending.composing_raw,
                &pending.recent_snapshots,
            ) {
                self.stats.rollover_fixed += 1;
                chosen = recovered;
            }
        }

        let now = env.now();
        let final_chosen = self.deduplicate_special_digit_slot_if_needed(
            &chosen,
            &pending.composing_raw,
            now,
            sink,
        );
        if !final_chosen.is_empty() {
            if pending.is_digit {
                self.stats.cn_digit += 1;
                self.last_digit_commit = Some(LastDigitCommit {
                    text: final_chosen.clone(),
                    pinyin: pending.composing_raw,
                    timestamp: now,
                });
            } else {
                self.stats.cn_space += 1;
            }
            self.last_commit_was_chinese = true;
            self.emit_commit(&final_chosen, &pending.source_label, env, sink);
        }
        self.reset_composition_state(env);
        if allow_sync_read {
            env.schedule(TimerKind::PostCommit, 0.04);
        }
    }

    fn commit_candidate(
        &mut self,
        snap: CandidateSnapshot,
        index: usize,
        is_digit: bool,
        source_label: String,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        let now = env.now();
        let dt = now - self.last_composing_letter_time;
        self.record_composition_snapshot(&snap);
        let raw_snap = self.composing_raw.clone();
        let history_copy = self.recent_composition_snapshots.clone();

        let idx = index.clamp(1, snap.items.len().max(1));
        let raw_chosen = snap
            .text_for_index(idx)
            .or_else(|| snap.items.first().map(|i| i.text.as_str()))
            .unwrap_or("")
            .to_string();
        let pinyin_mismatch = !is_digit
            && !raw_snap.is_empty()
            && !PinyinMatcher::covers(&raw_chosen, &raw_snap);

        if dt < 0.065 || pinyin_mismatch {
            let initial_summary = snap.summary();
            self.pending_rollover = Some(PendingRolloverCommit {
                target_index: index,
                is_digit,
                source_label,
                composing_raw: raw_snap,
                best_snapshot: snap,
                initial_summary,
                recent_snapshots: history_copy,
            });
            env.schedule(TimerKind::Rollover, 0.028);
            return;
        }

        let chosen = self.deduplicate_special_digit_slot_if_needed(&raw_chosen, &raw_snap, now, sink);
        if !chosen.is_empty() {
            if is_digit {
                self.stats.cn_digit += 1;
                self.last_digit_commit = Some(LastDigitCommit {
                    text: chosen.clone(),
                    pinyin: raw_snap,
                    timestamp: now,
                });
            } else {
                self.stats.cn_space += 1;
            }
            self.last_commit_was_chinese = true;
            self.emit_commit(&chosen, &source_label, env, sink);
        }
        self.reset_composition_state(env);
        env.schedule(TimerKind::PostCommit, 0.055);
    }

    fn flush_pending_english_now(
        &mut self,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        env.cancel(TimerKind::PendingEnglish);
        if !self.pending_english.is_empty() {
            let text = std::mem::take(&mut self.pending_english);
            self.stats.en_commits += 1;
            self.last_commit_was_chinese = false;
            self.last_digit_commit = None;
            self.emit_commit(&text, "en_direct", env, sink);
        }
    }

    fn resolve_pending_punct(
        &mut self,
        force_commit_if_closed: bool,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        let Some(pending) = self.pending_punct.take() else {
            return;
        };
        env.cancel(TimerKind::PunctCommit);

        let post_snap = env.read_candidate_snapshot_sync();
        if let Some(post_snap) = &post_snap {
            if pending.can_be_page_turn {
                self.highlight_index = 1;
                self.last_first_candidate = post_snap
                    .items
                    .first()
                    .map(|i| i.text.clone())
                    .unwrap_or_default();
                self.record_composition_snapshot(post_snap);
                return;
            }
        }

        if force_commit_if_closed || post_snap.is_none() {
            let idx = pending
                .highlight_index
                .clamp(1, pending.pre_snapshot.items.len().max(1));
            let mut raw_chosen = pending
                .pre_snapshot
                .text_for_index(idx)
                .or_else(|| pending.pre_snapshot.items.first().map(|i| i.text.as_str()))
                .unwrap_or("")
                .to_string();
            if !pending.composing_raw.is_empty()
                && !PinyinMatcher::covers(&raw_chosen, &pending.composing_raw)
            {
                if let Some(recovered) = PinyinMatcher::recover_from_history(
                    &raw_chosen,
                    &pending.composing_raw,
                    &pending.recent_snapshots,
                ) {
                    self.stats.rollover_fixed += 1;
                    raw_chosen = recovered;
                }
            }
            let now = env.now();
            let chosen = self.deduplicate_special_digit_slot_if_needed(
                &raw_chosen,
                &pending.composing_raw,
                now,
                sink,
            );
            let punct = cn_punct_for(&pending.typed_char).unwrap_or(pending.typed_char.as_str());
            if !chosen.is_empty() {
                self.stats.cn_punct += 1;
                self.last_commit_was_chinese = true;
                let combined = format!("{chosen}{punct}");
                self.emit_commit(&combined, &format!("cand_punct[{idx}]"), env, sink);
            }
            self.reset_composition_state(env);
        }
    }

    fn schedule_pending_punct(
        &mut self,
        snap: CandidateSnapshot,
        typed_char: String,
        can_be_page_turn: bool,
        env: &mut dyn EngineEnvironment,
    ) {
        self.record_composition_snapshot(&snap);
        self.pending_punct = Some(PendingPunctCommit {
            pre_snapshot: snap,
            highlight_index: self.highlight_index,
            typed_char,
            composing_raw: self.composing_raw.clone(),
            can_be_page_turn,
            recent_snapshots: self.recent_composition_snapshots.clone(),
        });
        env.schedule(TimerKind::PunctCommit, 0.055);
    }

    pub fn handle_key_down(
        &mut self,
        event: &KeyInputEvent,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        if self.pending_rollover.is_some() {
            let allow_sync = matches!(event.key, KeyCode::Return);
            self.flush_pending_rollover(allow_sync, env, sink);
        }
        if self.pending_punct.is_some() {
            self.resolve_pending_punct(false, env, sink);
        }

        // 0. User pause guard
        if self.is_paused {
            env.cancel(TimerKind::PendingEnglish);
            self.pending_english.clear();
            self.reset_composition_state(env);
            return;
        }

        // 1. Unconditional password / Secure Input guard
        if env.is_secure_input_enabled() {
            if !self.secure_warning_shown {
                self.secure_warning_shown = true;
                sink.on_secure_input_changed(true);
            }
            self.stats.secure_skips += 1;
            env.cancel(TimerKind::PendingEnglish);
            self.pending_english.clear();
            self.reset_composition_state(env);
            return;
        } else if self.secure_warning_shown {
            self.secure_warning_shown = false;
            sink.on_secure_input_changed(false);
        }

        // 2. Self-process, app blacklist & sensitive window-title guard
        let app_name = env.frontmost_app_name();
        let bundle_id = env.frontmost_app_bundle_id();
        let title_excluded = env
            .frontmost_window_title()
            .as_deref()
            .map(|t| self.config.is_title_excluded(t))
            .unwrap_or(false);
        if is_self_app(&bundle_id, &app_name)
            || is_system_auth_app(&bundle_id, &app_name)
            || self.config.is_app_excluded(&bundle_id, &app_name)
            || title_excluded
        {
            self.stats.blacklist_skips += 1;
            env.cancel(TimerKind::PendingEnglish);
            self.pending_english.clear();
            self.reset_composition_state(env);
            return;
        }

        env.schedule(TimerKind::IdleFlush, self.idle_flush_secs);

        // 3. Explicit editing shortcuts (Cmd on macOS, Ctrl on Win/Linux)
        if event.is_primary_mod && !event.is_alt {
            match event.key {
                KeyCode::Backspace => {
                    self.flush_pending_english_now(env, sink);
                    self.stats.edits += 1;
                    self.last_digit_commit = None;
                    self.emit_edit("cmd_backspace", env, sink);
                }
                KeyCode::LetterA => {
                    self.flush_pending_english_now(env, sink);
                    self.editor.mark_select_all();
                }
                KeyCode::LetterZ => {
                    self.flush_pending_english_now(env, sink);
                    self.stats.edits += 1;
                    let name = if event.is_shift { "⌘⇧Z" } else { "⌘Z" };
                    self.emit_edit_shortcut(name, None, env, sink);
                }
                KeyCode::LetterX => {
                    self.flush_pending_english_now(env, sink);
                    self.stats.edits += 1;
                    self.emit_edit_shortcut("⌘X", None, env, sink);
                }
                KeyCode::LetterV => {
                    self.flush_pending_english_now(env, sink);
                    self.stats.edits += 1;
                    if self.include_paste {
                        let pasted = env.clipboard_string();
                        self.emit_edit_shortcut("⌘V", pasted.as_deref(), env, sink);
                    } else {
                        self.emit_edit_shortcut("⌘V", None, env, sink);
                    }
                }
                _ => {
                    // Non-editing shortcuts (e.g. ⌘Tab, ⌘Space, ⌘W, ⌘1..9) often switch
                    // focus/app; flush pending English letters under the current app first.
                    self.flush_pending_english_now(env, sink);
                }
            }
            return;
        }

        if event.is_alt && !event.is_primary_mod && !event.is_ctrl {
            if event.key == KeyCode::Backspace {
                self.flush_pending_english_now(env, sink);
                self.stats.edits += 1;
                self.last_digit_commit = None;
                self.emit_edit("opt_backspace", env, sink);
            } else {
                // Global launcher hotkeys (e.g. ⌥Space for Raycast/Alfred) move focus
                // without activating a new app; flush pending letters before focus leaves.
                self.flush_pending_english_now(env, sink);
            }
            return;
        }

        if event.is_ctrl {
            self.flush_pending_english_now(env, sink);
            return;
        }

        // 4. Exact Backspace handling (NEVER uses closed-window grace)
        if event.key == KeyCode::Backspace {
            let live_snap = env.read_candidate_snapshot_sync();
            if live_snap.is_some() && (self.is_composing || !self.composing_raw.is_empty()) {
                self.composing_raw.pop();
                self.last_composing_letter_time = env.now();
                self.highlight_index = 1;
                // Pre-backspace candidate frames no longer match the edited pinyin
                self.recent_composition_snapshots.clear();
                if self.composing_raw.is_empty() {
                    self.reset_composition_state(env);
                }
                return;
            }
            if self.is_composing && !self.composing_raw.is_empty() {
                self.reset_composition_state(env);
                return;
            }
            self.reset_composition_state(env);
            self.last_digit_commit = None;
            if !self.pending_english.is_empty() {
                self.pending_english.pop();
                if self.pending_english.is_empty() {
                    env.cancel(TimerKind::PendingEnglish);
                }
            } else {
                self.stats.edits += 1;
                self.emit_edit("backspace", env, sink);
            }
            return;
        }

        // 5. Resolve candidate snapshot
        let snap = env.resolve_candidate_snapshot_for_key();

        // --- CASE A: Candidate bar is active ---
        if let Some(snap) = snap {
            if !self.pending_english.is_empty() {
                env.cancel(TimerKind::PendingEnglish);
                self.composing_raw.push_str(&self.pending_english);
                self.pending_english.clear();
            }
            self.is_composing = true;
            self.record_composition_snapshot(&snap);

            match event.key {
                KeyCode::Escape => {
                    self.stats.cancels += 1;
                    self.reset_composition_state(env);
                    return;
                }
                KeyCode::Space => {
                    let idx = self.highlight_index.clamp(1, snap.items.len().max(1));
                    self.commit_candidate(
                        snap,
                        idx,
                        false,
                        format!("cand_space[{idx}]"),
                        env,
                        sink,
                    );
                    return;
                }
                KeyCode::Return => {
                    let raw = self.composing_raw.clone();
                    if !raw.is_empty() {
                        self.stats.enter_raw_commits += 1;
                        self.last_commit_was_chinese = false;
                        self.last_digit_commit = None;
                        self.emit_commit(&raw, "cand_enter_raw", env, sink);
                    }
                    self.reset_composition_state(env);
                    return;
                }
                KeyCode::Right | KeyCode::Down | KeyCode::Tab => {
                    if self.highlight_index < snap.items.len() {
                        self.highlight_index += 1;
                    }
                    return;
                }
                KeyCode::Left | KeyCode::Up => {
                    if self.highlight_index > 1 {
                        self.highlight_index -= 1;
                    }
                    return;
                }
                _ => {}
            }

            // Digit selection 1-9
            let digit = match event.key {
                KeyCode::Digit(d) if !event.is_shift => Some(d as usize),
                _ if !event.is_shift && event.chars.len() == 1 => {
                    let b = event.chars.as_bytes()[0];
                    if (b'1'..=b'9').contains(&b) {
                        Some((b - b'0') as usize)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(d) = digit {
                if snap.text_for_index(d).is_some() {
                    self.commit_candidate(snap, d, true, format!("cand_num[{d}]"), env, sink);
                    return;
                }
            }

            if !event.is_shift && event.key == KeyCode::PageTurnOrPunct {
                self.schedule_pending_punct(snap, event.chars.clone(), true, env);
                return;
            }

            if let Some(first_ch) = event.chars.chars().next() {
                if first_ch.is_alphabetic() || event.chars == "'" {
                    self.composing_raw.push_str(&event.chars);
                    self.last_composing_letter_time = env.now();
                    self.highlight_index = 1;
                    return;
                }
                if !first_ch.is_control() {
                    self.schedule_pending_punct(snap, event.chars.clone(), false, env);
                }
            }
            return;
        }

        // --- CASE B: No candidate bar on screen ---
        match event.key {
            KeyCode::Return => {
                self.flush_pending_english_now(env, sink);
                self.last_digit_commit = None;
                self.emit_commit("\n", "enter", env, sink);
                return;
            }
            KeyCode::ForwardDelete => {
                self.flush_pending_english_now(env, sink);
                self.stats.edits += 1;
                self.last_digit_commit = None;
                self.emit_edit("forward_delete", env, sink);
                return;
            }
            KeyCode::Left => {
                self.flush_pending_english_now(env, sink);
                self.editor.move_cursor(-1);
                return;
            }
            KeyCode::Right => {
                self.flush_pending_english_now(env, sink);
                self.editor.move_cursor(1);
                return;
            }
            KeyCode::Escape | KeyCode::Tab | KeyCode::Down | KeyCode::Up => {
                self.flush_pending_english_now(env, sink);
                return;
            }
            _ => {}
        }

        let Some(first_ch) = event.chars.chars().next() else {
            return;
        };
        if first_ch.is_control() {
            return;
        }

        if env.is_cjk_ime_active() && first_ch.is_alphabetic() {
            self.pending_english.push_str(&event.chars);
            self.last_composing_letter_time = env.now();
            env.schedule(TimerKind::PendingEnglish, 0.075);
        } else {
            self.flush_pending_english_now(env, sink);
            self.last_digit_commit = None;
            let mut out_str = event.chars.clone();
            if env.is_cjk_ime_active() {
                if let Some(cn_p) = cn_punct_for(&event.chars) {
                    let prev_ch = self.editor.last_edited_char();
                    let prev_is_digit = prev_ch.map(|c| c.is_ascii_digit()).unwrap_or(false);
                    let prev_is_ascii_alnum =
                        prev_ch.map(|c| c.is_ascii_alphanumeric()).unwrap_or(false);
                    let keep_ascii = match event.chars.as_str() {
                        // Preserve decimals (3.14) and filenames/domains (README.md, github.com)
                        "." => prev_is_digit || (!self.last_commit_was_chinese && prev_is_ascii_alnum),
                        // Preserve times (18:51) and URL schemes (https:)
                        ":" => prev_is_digit || (!self.last_commit_was_chinese && prev_is_ascii_alnum),
                        _ => false,
                    };
                    if !keep_ascii {
                        out_str = cn_p.to_string();
                    }
                }
            } else if first_ch.is_alphabetic() {
                self.last_commit_was_chinese = false;
            }
            self.stats.en_commits += 1;
            self.emit_commit(&out_str, "en_direct", env, sink);
        }
    }

    pub fn handle_mouse_down(
        &mut self,
        pt: Point,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        if self.pending_rollover.is_some() {
            self.flush_pending_rollover(false, env, sink);
        }
        if self.is_paused || env.is_secure_input_enabled() {
            return;
        }
        let app_name = env.frontmost_app_name();
        let bundle_id = env.frontmost_app_bundle_id();
        let title_excluded = env
            .frontmost_window_title()
            .as_deref()
            .map(|t| self.config.is_title_excluded(t))
            .unwrap_or(false);
        if is_self_app(&bundle_id, &app_name)
            || is_system_auth_app(&bundle_id, &app_name)
            || self.config.is_app_excluded(&bundle_id, &app_name)
            || title_excluded
        {
            return;
        }

        let Some(snap) = env.resolve_candidate_snapshot_for_key() else {
            self.editor.reset_cursor_to_end();
            return;
        };

        if snap.window_frame.inset_by(-4.0, -4.0).contains(pt) {
            for item in &snap.items {
                if item.frame.inset_by(-6.0, -6.0).contains(pt) {
                    let now = env.now();
                    let raw = self.composing_raw.clone();
                    let chosen =
                        self.deduplicate_special_digit_slot_if_needed(&item.text, &raw, now, sink);
                    self.stats.cn_click += 1;
                    self.last_commit_was_chinese = true;
                    self.emit_commit(&chosen, &format!("cand_click[{}]", item.index), env, sink);
                    self.reset_composition_state(env);
                    env.schedule(TimerKind::PostCommit, 0.055);
                    return;
                }
            }
        } else if self.is_composing {
            env.schedule(TimerKind::PostCommit, 0.06);
        }
    }

    pub fn flush_all(
        &mut self,
        reason: &str,
        env: &mut dyn EngineEnvironment,
        sink: &mut dyn OutputSink,
    ) {
        self.flush_pending_rollover(false, env, sink);
        self.resolve_pending_punct(true, env, sink);
        self.flush_pending_english_now(env, sink);
        let app_name = env.frontmost_app_name();
        let bundle_id = env.frontmost_app_bundle_id();
        if let Some(flushed) = self.editor.flush(reason, &app_name, &bundle_id) {
            sink.on_line_flushed(flushed);
        }
    }
}
