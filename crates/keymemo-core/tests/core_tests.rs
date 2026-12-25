use keymemo_core::{
    init_vault_with_params, inspect_vault_state, sanitize_context_url, CandidateItem,
    CandidateParser, CandidateSnapshot, EngineEnvironment, Exporter, FlushedLine,
    ImeAdapterRegistry, InputStateMachine, KdfParams, KeyCode, KeyInputEvent, KeyMemoConfig,
    MemoEntry, OutputSink, PinyinMatcher, RawAxNode, Rect, TimerKind, VaultError, VaultInitState,
    VaultReader, VaultWriter,
};
use std::collections::HashMap;
use tempfile::TempDir;

struct MockEnv {
    now: f64,
    is_secure: bool,
    is_cjk_ime: bool,
    app_name: String,
    bundle_id: String,
    window_title: Option<String>,
    context_url: Option<String>,
    clipboard: Option<String>,
    live_snap: Option<CandidateSnapshot>,
    active_snap: Option<CandidateSnapshot>,
    closed_at: Option<f64>,
    timers: HashMap<TimerKind, f64>,
}

impl MockEnv {
    fn new() -> Self {
        Self {
            now: 1000.0,
            is_secure: false,
            is_cjk_ime: true,
            app_name: "WeChat".to_string(),
            bundle_id: "com.tencent.xinWeChat".to_string(),
            window_title: None,
            context_url: None,
            clipboard: None,
            live_snap: None,
            active_snap: None,
            closed_at: None,
            timers: HashMap::new(),
        }
    }

    fn set_window(&mut self, snap: Option<CandidateSnapshot>) {
        self.live_snap = snap.clone();
        if let Some(s) = snap {
            self.active_snap = Some(s);
            self.closed_at = None;
        } else if self.active_snap.is_some() && self.closed_at.is_none() {
            self.closed_at = Some(self.now);
        }
    }

    fn advance(&mut self, delta: f64, sm: &mut InputStateMachine, sink: &mut RecordingSink) {
        let target = self.now + delta;
        loop {
            let next = self
                .timers
                .iter()
                .min_by(|a, b| a.1.partial_cmp(b.1).unwrap())
                .map(|(&k, &t)| (k, t));
            let Some((kind, fire_at)) = next else {
                break;
            };
            if fire_at > target + 1e-9 {
                break;
            }
            self.timers.remove(&kind);
            self.now = fire_at;
            sm.handle_timer(kind, self, sink);
        }
        self.now = target;
    }
}

impl EngineEnvironment for MockEnv {
    fn now(&self) -> f64 {
        self.now
    }
    fn is_secure_input_enabled(&self) -> bool {
        self.is_secure
    }
    fn is_cjk_ime_active(&self) -> bool {
        self.is_cjk_ime
    }
    fn frontmost_app_name(&self) -> String {
        self.app_name.clone()
    }
    fn frontmost_app_bundle_id(&self) -> String {
        self.bundle_id.clone()
    }
    fn frontmost_window_title(&self) -> Option<String> {
        self.window_title.clone()
    }
    fn frontmost_context_url(&self) -> Option<String> {
        self.context_url.clone()
    }
    fn clipboard_string(&self) -> Option<String> {
        self.clipboard.clone()
    }
    fn read_candidate_snapshot_sync(&mut self) -> Option<CandidateSnapshot> {
        self.live_snap.clone()
    }
    fn resolve_candidate_snapshot_for_key(&mut self) -> Option<CandidateSnapshot> {
        if let Some(fresh) = &self.live_snap {
            return Some(fresh.clone());
        }
        if let Some(cached) = &self.active_snap {
            if let Some(closed_at) = self.closed_at {
                if self.now - closed_at < 0.30 {
                    return Some(cached.clone());
                }
            } else {
                return Some(cached.clone());
            }
        }
        None
    }
    fn consume_active_snapshot(&mut self) {
        self.active_snap = None;
        self.closed_at = None;
    }
    fn schedule(&mut self, kind: TimerKind, delay_secs: f64) {
        self.timers.insert(kind, self.now + delay_secs);
    }
    fn cancel(&mut self, kind: TimerKind) {
        self.timers.remove(&kind);
    }
}

#[derive(Default)]
struct RecordingSink {
    flushed: Vec<FlushedLine>,
    secure_events: Vec<bool>,
}

impl OutputSink for RecordingSink {
    fn on_line_flushed(&mut self, line: FlushedLine) {
        self.flushed.push(line);
    }
    fn on_secure_input_changed(&mut self, active: bool) {
        self.secure_events.push(active);
    }
}

fn make_snap(words: &[&str], ts: f64) -> CandidateSnapshot {
    let items = words
        .iter()
        .enumerate()
        .map(|(i, w)| CandidateItem {
            index: i + 1,
            text: (*w).to_string(),
            frame: Rect::new(558.0 + (i as f64) * 60.0, 530.0, 45.0, 26.0),
        })
        .collect();
    CandidateSnapshot {
        timestamp: ts,
        window_frame: Rect::new(550.0, 528.0, 484.0, 30.0),
        items,
    }
}

#[test]
fn vault_pubkey_write_passphrase_read_and_change_password() {
    let tmp = TempDir::new().unwrap();
    let vault_dir = tmp.path().join("vault");
    assert_eq!(inspect_vault_state(&vault_dir), VaultInitState::Uninitialized);

    // 1. Empty passphrase rejected; any non-empty passphrase (even 1 char) allowed
    assert!(matches!(
        init_vault_with_params(&vault_dir, "", KdfParams::fast_for_tests()),
        Err(VaultError::EmptyPassphrase)
    ));

    // 2. Initialize vault with a short 1-char user passphrase
    let (writer, reader) =
        init_vault_with_params(&vault_dir, "a", KdfParams::fast_for_tests()).unwrap();
    assert_eq!(inspect_vault_state(&vault_dir), VaultInitState::Initialized);
    drop(reader);

    // 3. Re-open write-only handle with ZERO password (simulates auto-start on reboot!)
    let boot_writer = VaultWriter::open(&vault_dir).unwrap();
    assert_eq!(boot_writer.public_key_bytes(), writer.public_key_bytes());

    let mut e1 = MemoEntry::new("Notes", "com.apple.Notes", "今天天气不错", "今天天气不错", false, "enter");
    e1.day_key = "2026-12-23".to_string();
    let mut e2 = MemoEntry::new("WeChat", "com.tencent.xinWeChat", "Rust 跨平台加密测试", "Rust 跨平台加密测试", false, "pause");
    e2.day_key = "2026-12-23".to_string();

    boot_writer.append(&e1).unwrap();
    boot_writer.append(&e2).unwrap();

    // Verify raw sharded file on disk contains zero plaintext
    let disk_raw = std::fs::read_to_string(vault_dir.join("2026-12-23.local.kmv2")).unwrap();
    assert!(!disk_raw.contains("今天天气不错"));
    assert!(!disk_raw.contains("Rust"));
    assert!(disk_raw.starts_with("v2:"));

    // 4. Wrong passphrase MUST fail
    assert!(matches!(
        VaultReader::unlock(&vault_dir, "wrong-password"),
        Err(VaultError::InvalidPassphrase)
    ));

    // 5. Correct passphrase decrypts all entries
    let unlocked = VaultReader::unlock(&vault_dir, "a").unwrap();
    let entries = unlocked.read_day("2026-12-23").unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].edited_text, "今天天气不错");
    assert_eq!(entries[1].edited_text, "Rust 跨平台加密测试");

    // 6. Change passphrase WITHOUT touching historical .kmv2 files
    VaultReader::change_passphrase_with_params(
        &vault_dir,
        "a",
        "1",
        KdfParams::fast_for_tests(),
    )
    .unwrap();
    assert!(VaultReader::unlock(&vault_dir, "a").is_err());

    // Old entries AND new entries written by existing writer still decrypt under new passphrase!
    let mut e3 = MemoEntry::new("Notes", "com.apple.Notes", "改完密码后无感写入", "改完密码后无感写入", false, "enter");
    e3.day_key = "2026-12-23".to_string();
    boot_writer.append(&e3).unwrap();

    let unlocked2 = VaultReader::unlock(&vault_dir, "1").unwrap();
    let all = unlocked2.read_day("2026-12-23").unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(all[2].edited_text, "改完密码后无感写入");

    // 7. Search & delete single entry
    let found = unlocked2.search("跨平台", None, 10).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, e2.id);

    assert!(unlocked2.delete_entry("2026-12-23", e2.id).unwrap());
    let after_del = unlocked2.read_day("2026-12-23").unwrap();
    assert_eq!(after_del.len(), 2);
}

#[test]
fn vault_refuses_init_when_kmv2_exists_without_meta() {
    let tmp = TempDir::new().unwrap();
    let vault_dir = tmp.path().join("vault");
    std::fs::create_dir_all(&vault_dir).unwrap();
    std::fs::write(vault_dir.join("2026-12-23.kmv2"), "v2:dummy\n").unwrap();

    assert_eq!(
        inspect_vault_state(&vault_dir),
        VaultInitState::CorruptMissingMeta
    );
    assert!(matches!(
        init_vault_with_params(&vault_dir, "secret123", KdfParams::fast_for_tests()),
        Err(VaultError::MissingMetaForExistingVault)
    ));
}

#[test]
fn vault_delete_uses_tombstone_and_preserves_unreadable_lines() {
    let tmp = TempDir::new().unwrap();
    let v1 = tmp.path().join("v1");
    let v2 = tmp.path().join("v2");
    let (w1, r1) = init_vault_with_params(&v1, "pass-one", KdfParams::fast_for_tests()).unwrap();
    let (w2, r2) = init_vault_with_params(&v2, "pass-two", KdfParams::fast_for_tests()).unwrap();

    let mut e1 = MemoEntry::new("A", "", "来自库1", "来自库1", false, "enter");
    e1.day_key = "2026-12-23".to_string();
    let mut e2 = MemoEntry::new("B", "", "来自库2", "来自库2", false, "enter");
    e2.day_key = "2026-12-23".to_string();

    w1.append(&e1).unwrap();
    w2.append(&e2).unwrap();

    // Merge unreadable line from v1 into v2's shard
    let line1 = std::fs::read_to_string(v1.join("2026-12-23.local.kmv2")).unwrap();
    let line2 = std::fs::read_to_string(v2.join("2026-12-23.local.kmv2")).unwrap();
    std::fs::write(v2.join("2026-12-23.local.kmv2"), format!("{line1}{line2}")).unwrap();

    // Deleting e2 from v2 appends an encrypted tombstone without rewriting or stripping line1
    assert!(r2.delete_entry("2026-12-23", e2.id).unwrap());
    assert!(r2.read_day("2026-12-23").unwrap().is_empty());

    let remaining = std::fs::read_to_string(v2.join("2026-12-23.local.kmv2")).unwrap();
    assert!(remaining.contains(line1.trim()));
    // Copy back to v1 and confirm r1 still decrypts its own entry cleanly
    std::fs::write(v1.join("2026-12-23.local.kmv2"), remaining).unwrap();
    assert_eq!(r1.read_day("2026-12-23").unwrap()[0].edited_text, "来自库1");
}

#[test]
fn vault_multidevice_shards_legacy_compat_and_day_tombstone() {
    let tmp = TempDir::new().unwrap();
    let vault_dir = tmp.path().join("vault");
    let (_w0, _r0) = init_vault_with_params(&vault_dir, "sync-pw", KdfParams::fast_for_tests()).unwrap();

    let writer_a = VaultWriter::open_with_device(&vault_dir, "macbook1").unwrap();
    let writer_b = VaultWriter::open_with_device(&vault_dir, "desktop2").unwrap();

    let mut e_legacy = MemoEntry::new("Notes", "com.apple.Notes", "旧格式记录", "旧格式记录", false, "enter");
    e_legacy.day_key = "2026-12-23".to_string();
    writer_a.append(&e_legacy).unwrap();
    // Simulate legacy unsharded filename `2026-12-23.kmv2`
    std::fs::rename(
        vault_dir.join("2026-12-23.macbook1.kmv2"),
        vault_dir.join("2026-12-23.kmv2"),
    )
    .unwrap();

    let mut e_a = MemoEntry::new("WeChat", "com.tencent.xinWeChat", "设备A消息", "设备A消息", false, "enter");
    e_a.day_key = "2026-12-23".to_string();
    let mut e_b = MemoEntry::new("Slack", "com.tinyspeck.slackmacgap", "设备B消息", "设备B消息", false, "enter");
    e_b.day_key = "2026-12-23".to_string();

    writer_a.append(&e_a).unwrap();
    writer_b.append(&e_b).unwrap();
    // Duplicate UUID across shards must be deduplicated on read
    writer_b.append(&e_a).unwrap();

    let reader_a = VaultReader::unlock_with_device(&vault_dir, "sync-pw", "macbook1").unwrap();
    let merged = reader_a.read_day("2026-12-23").unwrap();
    assert_eq!(merged.len(), 3);
    assert!(merged.iter().any(|e| e.edited_text == "旧格式记录"));
    assert!(merged.iter().any(|e| e.edited_text == "设备A消息"));
    assert!(merged.iter().any(|e| e.edited_text == "设备B消息"));

    // Delete day via DayTombstone from device A -> device B sees empty day
    assert!(reader_a.delete_day("2026-12-23").unwrap());
    let reader_b = VaultReader::unlock_with_device(&vault_dir, "sync-pw", "desktop2").unwrap();
    assert!(reader_b.read_day("2026-12-23").unwrap().is_empty());

    // A newer entry appended AFTER delete_day still appears!
    std::thread::sleep(std::time::Duration::from_millis(10));
    let mut e_after = MemoEntry::new("Notes", "com.apple.Notes", "清空后新写", "清空后新写", false, "enter");
    e_after.day_key = "2026-12-23".to_string();
    writer_b.append(&e_after).unwrap();

    let after = reader_a.read_day("2026-12-23").unwrap();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].edited_text, "清空后新写");
}

#[test]
fn state_machine_unconditionally_skips_self_app() {
    let mut env = MockEnv::new();
    env.is_cjk_ime = false;
    let mut sink = RecordingSink::default();

    // Even if user clears excluded_apps completely, KeyMemo MUST NEVER record itself!
    let mut cfg = KeyMemoConfig::default();
    cfg.excluded_apps.clear();
    let mut sm = InputStateMachine::new(cfg);

    env.bundle_id = "dev.keymemo.desktop".to_string();
    env.app_name = "KeyMemo".to_string();
    for ch in "my-master-password".chars() {
        sm.handle_key_down(
            &KeyInputEvent::simple(KeyCode::Other(0), ch.to_string()),
            &mut env,
            &mut sink,
        );
    }
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Return, "\r"), &mut env, &mut sink);
    sm.flush_all("manual", &mut env, &mut sink);
    assert!(sink.flushed.is_empty());
}

#[test]
fn ime_adapter_registry_routes_known_and_unknown_sources() {
    let reg = ImeAdapterRegistry::new();
    let wetype = reg.match_input_source("com.tencent.inputmethod.wetype.pinyin");
    assert!(wetype.is_some());
    assert_eq!(wetype.unwrap().id(), "wetype");
    assert!(reg.match_input_source("com.apple.keylayout.ABC").is_none());
}

#[test]
fn candidate_parser_filters_reused_pool_stale_nodes() {
    let win = Rect::new(550.0, 528.0, 484.0, 30.0);
    let nodes = vec![
        RawAxNode {
            role: "AXButton".into(),
            description: "".into(),
            value: "".into(),
            frame: Rect::new(976.0, 530.0, 26.0, 26.0),
        },
        RawAxNode {
            role: "AXStaticText".into(),
            description: "".into(),
            value: "1".into(),
            frame: Rect::new(558.0, 530.0, 11.0, 26.0),
        },
        RawAxNode {
            role: "AXStaticText".into(),
            description: "".into(),
            value: "东京".into(),
            frame: Rect::new(569.0, 530.0, 32.0, 26.0),
        },
        RawAxNode {
            role: "AXStaticText".into(),
            description: "".into(),
            value: "2".into(),
            frame: Rect::new(617.0, 530.0, 11.0, 26.0),
        },
        RawAxNode {
            role: "AXStaticText".into(),
            description: "".into(),
            value: "冬季".into(),
            frame: Rect::new(628.0, 530.0, 32.0, 26.0),
        },
        RawAxNode {
            role: "AXStaticText".into(),
            description: "".into(),
            value: "3".into(),
            frame: Rect::new(600.0, 530.0, 11.0, 26.0),
        },
        RawAxNode {
            role: "AXStaticText".into(),
            description: "".into(),
            value: "脏节点".into(),
            frame: Rect::new(611.0, 530.0, 32.0, 26.0),
        },
    ];
    let snap = CandidateParser::parse(win, &nodes, 1.0).unwrap();
    let words: Vec<&str> = snap.items.iter().map(|i| i.text.as_str()).collect();
    assert_eq!(words, vec!["东京", "冬季"]);
}

#[test]
fn pinyin_matcher_covers_heteronyms_and_rejects_extra_syllables() {
    assert!(PinyinMatcher::covers("我要", "woyao"));
    assert!(PinyinMatcher::covers("什么", "shenm"));
    assert!(!PinyinMatcher::covers("我呀", "woyao"));
    assert!(!PinyinMatcher::covers("我要的", "woyao"));
    assert!(!PinyinMatcher::covers("什", "shenm"));
    // Multi-pronunciation heteronym check: 银行 (yinhang) & 步行 (buxing)
    assert!(PinyinMatcher::covers("银行", "yinhang"));
    assert!(PinyinMatcher::covers("步行", "buxing"));
}

#[test]
fn state_machine_rollover_recovery_and_backspace_and_fast_punct() {
    let mut env = MockEnv::new();
    let mut sink = RecordingSink::default();
    let mut sm = InputStateMachine::new(KeyMemoConfig::default());

    // 1. Fast typing after punctuation commit must NOT drop word
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(38), "j"), &mut env, &mut sink);
    env.advance(0.02, &mut sm, &mut sink);
    let s1 = make_snap(&["今天", "锦天"], env.now);
    env.set_window(Some(s1.clone()));
    sm.handle_snapshot_update(Some(s1), &mut env, &mut sink);

    env.advance(0.05, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::PageTurnOrPunct, ","), &mut env, &mut sink);
    env.set_window(None);

    // 25ms later (before 55ms punct timer) immediately type 'w'
    env.advance(0.025, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(13), "w"), &mut env, &mut sink);
    env.advance(0.020, &mut sm, &mut sink);
    let s2 = make_snap(&["我", "为"], env.now);
    env.set_window(Some(s2.clone()));
    sm.handle_snapshot_update(Some(s2), &mut env, &mut sink);

    env.advance(0.04, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Space, " "), &mut env, &mut sink);
    env.set_window(None);
    sm.flush_all("manual", &mut env, &mut sink);

    assert_eq!(sink.flushed.last().unwrap().edited, "今天，我");
}

#[test]
fn state_machine_skips_secure_input_and_blacklisted_apps() {
    let mut env = MockEnv::new();
    let mut sink = RecordingSink::default();
    let mut sm = InputStateMachine::new(KeyMemoConfig::default());

    env.is_secure = true;
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(0), "p"), &mut env, &mut sink);
    assert_eq!(sm.stats.secure_skips, 1);
    assert_eq!(sink.secure_events, vec![true]);

    env.is_secure = false;
    env.app_name = "1Password".to_string();
    env.bundle_id = "com.1password.1password".to_string();
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(0), "s"), &mut env, &mut sink);
    assert_eq!(sm.stats.blacklist_skips, 1);

    sm.flush_all("manual", &mut env, &mut sink);
    assert!(sink.flushed.is_empty());
}

#[test]
fn state_machine_recovers_fast_rollover_from_recent_snapshots() {
    let mut env = MockEnv::new();
    let mut sink = RecordingSink::default();
    let mut sm = InputStateMachine::new(KeyMemoConfig::default());

    for ch in ['w', 'o', 'y', 'a'] {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
        env.advance(0.015, &mut sm, &mut sink);
    }
    let s1 = make_snap(&["我呀", "我要"], env.now);
    env.set_window(Some(s1.clone()));
    sm.handle_snapshot_update(Some(s1), &mut env, &mut sink);

    // Rapid rollover: 'o' then Space only 4ms later while AX still shows stale ["我呀", "我要"]
    env.advance(0.010, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(31), "o"), &mut env, &mut sink);
    env.advance(0.004, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Space, " "), &mut env, &mut sink);
    env.set_window(None);

    env.advance(0.030, &mut sm, &mut sink);
    sm.flush_all("manual", &mut env, &mut sink);

    assert_eq!(sink.flushed.last().unwrap().edited, "我要");
    assert_eq!(sm.stats.rollover_fixed, 1);
}

#[test]
fn state_machine_deduplicates_wetype_special_digit_slot() {
    let mut env = MockEnv::new();
    let mut sink = RecordingSink::default();
    let mut sm = InputStateMachine::new(KeyMemoConfig::default());

    for ch in "shijian".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
        env.advance(0.02, &mut sm, &mut sink);
    }
    let s1 = make_snap(&["时间", "事件"], env.now);
    env.set_window(Some(s1.clone()));
    sm.handle_snapshot_update(Some(s1), &mut env, &mut sink);

    // User presses digit 2 -> commits "事件", while WeType retained "shijian" internally
    env.advance(0.06, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Digit(2), "2"), &mut env, &mut sink);
    env.set_window(None);

    // Next user types "jiu" -> WeType shows combined "事件就"
    env.advance(0.10, &mut sm, &mut sink);
    for ch in "jiu".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
        env.advance(0.02, &mut sm, &mut sink);
    }
    let s2 = make_snap(&["事件就"], env.now);
    env.set_window(Some(s2.clone()));
    sm.handle_snapshot_update(Some(s2), &mut env, &mut sink);

    env.advance(0.06, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Space, " "), &mut env, &mut sink);
    env.set_window(None);
    sm.flush_all("manual", &mut env, &mut sink);

    assert_eq!(sink.flushed.last().unwrap().edited, "事件就");
    assert_eq!(sm.stats.special_slot_deduped, 1);
}

#[test]
fn state_machine_backspace_exits_composition_and_deletes_committed_chars() {
    let mut env = MockEnv::new();
    let mut sink = RecordingSink::default();
    let mut sm = InputStateMachine::new(KeyMemoConfig::default());

    // Commit "通过"
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), "t"), &mut env, &mut sink);
    let s1 = make_snap(&["通过"], env.now);
    env.set_window(Some(s1.clone()));
    sm.handle_snapshot_update(Some(s1), &mut env, &mut sink);
    env.advance(0.06, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Space, " "), &mut env, &mut sink);
    env.set_window(None);

    // Type 1 letter 'a' into composition, then press Backspace twice quickly (within 80ms!)
    env.advance(0.05, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(0), "a"), &mut env, &mut sink);
    let s2 = make_snap(&["啊"], env.now);
    env.set_window(Some(s2.clone()));
    sm.handle_snapshot_update(Some(s2), &mut env, &mut sink);

    // 1st Backspace clears 'a' from composition
    env.advance(0.03, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Backspace, ""), &mut env, &mut sink);
    env.set_window(None);

    // 2nd Backspace 80ms later MUST delete "过" instead of being swallowed by closed-window grace!
    env.advance(0.08, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Backspace, ""), &mut env, &mut sink);
    sm.flush_all("manual", &mut env, &mut sink);

    assert_eq!(sink.flushed.last().unwrap().edited, "通");
}

#[test]
fn state_machine_paste_opt_in_and_select_all_replace() {
    let mut env = MockEnv::new();
    env.is_cjk_ime = false;
    env.clipboard = Some("secret-clipboard".to_string());
    let mut sink = RecordingSink::default();

    // Default: paste content NOT captured (only marker)
    let mut sm = InputStateMachine::new(KeyMemoConfig::default());
    let mut paste_ev = KeyInputEvent::simple(KeyCode::LetterV, "v");
    paste_ev.is_primary_mod = true;
    sm.handle_key_down(&paste_ev, &mut env, &mut sink);
    sm.flush_all("manual", &mut env, &mut sink);
    assert_eq!(sink.flushed.last().unwrap().raw, "[⌘V]");
    assert_eq!(sink.flushed.last().unwrap().edited, "");

    // Opt-in enabled + Cmd+A replace
    let mut cfg = KeyMemoConfig::default();
    cfg.include_paste_content = true;
    sm.apply_config(cfg);
    sm.handle_key_down(&paste_ev, &mut env, &mut sink);

    let mut sel_all = KeyInputEvent::simple(KeyCode::LetterA, "a");
    sel_all.is_primary_mod = true;
    sm.handle_key_down(&sel_all, &mut env, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(0), "x"), &mut env, &mut sink);
    sm.flush_all("manual", &mut env, &mut sink);
    assert_eq!(sink.flushed.last().unwrap().edited, "x");
}

#[test]
fn state_machine_recovers_stale_snapshot_after_backspace_and_pinyin_mismatch() {
    let mut env = MockEnv::new();
    let mut sink = RecordingSink::default();
    let mut sm = InputStateMachine::new(KeyMemoConfig::default());

    // 1. User accidentally types "zaghaode" -> WeType paints "咋刚好的"
    for ch in "zaghaode".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
        env.advance(0.015, &mut sm, &mut sink);
    }
    let stale_snap = make_snap(&["咋刚好的"], env.now);
    env.set_window(Some(stale_snap.clone()));
    sm.handle_snapshot_update(Some(stale_snap), &mut env, &mut sink);

    // 2. User backspaces inside composition ("zaghaode" -> "z") and retypes "hanghaode" ("zhanghaode")
    for _ in 0..7 {
        env.advance(0.02, &mut sm, &mut sink);
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Backspace, ""), &mut env, &mut sink);
    }
    for ch in "hanghaode".chars() {
        env.advance(0.015, &mut sm, &mut sink);
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
    }

    // 3. Even 90ms later (>65ms rollover window!), AX is still stale showing "咋刚好的" when Space is pressed.
    // Because PinyinMatcher::covers("咋刚好的", "zhanghaode") == false, rollover MUST trigger and wait!
    env.advance(0.090, &mut sm, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Space, " "), &mut env, &mut sink);

    // 12ms later WeType's AX updates to "账号的" before the 28ms rollover fires
    env.advance(0.012, &mut sm, &mut sink);
    let fresh_snap = make_snap(&["账号的"], env.now);
    env.set_window(Some(fresh_snap.clone()));
    sm.handle_snapshot_update(Some(fresh_snap), &mut env, &mut sink);

    // User immediately hits Return to send chat message -> flushes rollover cleanly
    env.advance(0.010, &mut sm, &mut sink);
    env.set_window(None);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Return, "\r"), &mut env, &mut sink);

    assert_eq!(sink.flushed.last().unwrap().edited, "账号的");
    assert!(sm.stats.rollover_fixed >= 1);
}

#[test]
fn state_machine_converts_cn_comma_after_english_word_in_cjk_ime() {
    let mut env = MockEnv::new();
    env.is_cjk_ime = true;
    let mut sink = RecordingSink::default();
    let mut sm = InputStateMachine::new(KeyMemoConfig::default());

    // Type "MIT" as raw English inside CJK IME (committed via Enter raw)
    for ch in "MIT".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
    }
    env.advance(0.09, &mut sm, &mut sink); // PendingEnglish flushes "MIT", last_commit_was_chinese = false

    // Press "," while CJK IME is STILL active -> must become full-width "，"
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::PageTurnOrPunct, ","), &mut env, &mut sink);

    // Numeric decimal "3.14" must still keep ASCII "."
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Digit(3), "3"), &mut env, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::PageTurnOrPunct, "."), &mut env, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Digit(1), "1"), &mut env, &mut sink);
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Digit(4), "4"), &mut env, &mut sink);
    sm.flush_all("manual", &mut env, &mut sink);

    assert_eq!(sink.flushed.last().unwrap().edited, "MIT，3.14");
}

#[test]
fn pinyin_matcher_never_picks_emoji_or_kaomoji_candidates() {
    assert!(!PinyinMatcher::covers("✅", "dui"));
    assert!(!PinyinMatcher::covers("👀", "kankan"));
    assert!(!PinyinMatcher::covers("🔍", "cha"));
    assert!(!PinyinMatcher::covers("(ο´･д･)??", "zenme"));
    // Mixed Hanzi + emoji with valid syllables still covers its pinyin
    assert!(PinyinMatcher::covers("笑死😯", "xiaosi"));

    // During rollover recovery, an emoji at slot 2 MUST NOT hijack the Chinese word!
    let snap = make_snap(&["都", "✅", "对"], 100.0);
    let recovered = PinyinMatcher::recover_from_history("都", "dui", &[snap]);
    assert_eq!(recovered.as_deref(), Some("对"));

    // If only an emoji is at slot 2 with no matching Hanzi, return None rather than picking the emoji
    let snap_only_emoji = make_snap(&["怎", "(ο´･д･)??"], 100.0);
    assert_eq!(
        PinyinMatcher::recover_from_history("怎", "zenme", &[snap_only_emoji]),
        None
    );
}

#[test]
fn noise_filter_drops_browser_single_char_and_empty_noise_but_keeps_real_drafts() {
    use keymemo_core::is_low_value_noise_line;

    // Chrome single ASCII char launch -> noise
    assert!(is_low_value_noise_line(&FlushedLine {
        app_name: "Google Chrome".into(),
        app_bundle_id: "com.google.Chrome".into(),
        window_title: None,
        context_url: None,
        reason: "enter".into(),
        raw: "x".into(),
        edited: "x".into(),
        had_edits: false,
    }));
    // Chat app single-char reply -> KEEP
    assert!(!is_low_value_noise_line(&FlushedLine {
        app_name: "飞书".into(),
        app_bundle_id: "com.electron.lark".into(),
        window_title: None,
        context_url: None,
        reason: "enter".into(),
        raw: "1".into(),
        edited: "1".into(),
        had_edits: false,
    }));
    // Paste-only empty editedText -> noise
    assert!(is_low_value_noise_line(&FlushedLine {
        app_name: "WeChat".into(),
        app_bundle_id: "com.tencent.xinWeChat".into(),
        window_title: None,
        context_url: None,
        reason: "enter".into(),
        raw: "[⌘V]".into(),
        edited: "".into(),
        had_edits: true,
    }));
    // Meaningful deleted draft (>=4 chars) -> KEEP
    assert!(!is_low_value_noise_line(&FlushedLine {
        app_name: "WeChat".into(),
        app_bundle_id: "com.tencent.xinWeChat".into(),
        window_title: None,
        context_url: None,
        reason: "pause".into(),
        raw: "算了不发了[⌘⌫]".into(),
        edited: "".into(),
        had_edits: true,
    }));
}

#[test]
fn config_persists_missing_device_id_once_and_uses_7s_idle_default() {
    let tmp = TempDir::new().unwrap();
    let cfg_path = tmp.path().join("config.json");

    // Simulate legacy config.json without deviceId
    std::fs::write(&cfg_path, r#"{"includePasteContent":false}"#).unwrap();
    let c1 = KeyMemoConfig::load_or_default(&cfg_path);
    assert_eq!(c1.device_id.len(), 8);
    assert!((c1.idle_flush_secs - 7.0).abs() < 1e-6);

    // Second load MUST return the exact same persisted device_id
    let c2 = KeyMemoConfig::load_or_default(&cfg_path);
    assert_eq!(c1.device_id, c2.device_id);
}

#[test]
fn sanitize_context_url_strips_secrets_and_rejects_local_files() {
    assert_eq!(
        sanitize_context_url("https://user:pass@github.com/liur-me/keymemo?token=secret#top").as_deref(),
        Some("https://github.com/liur-me/keymemo")
    );
    assert_eq!(
        sanitize_context_url("http://localhost:3000/").as_deref(),
        Some("http://localhost:3000")
    );
    assert_eq!(sanitize_context_url("file:///Users/alice/secret.txt"), None);
    assert_eq!(sanitize_context_url("javascript:alert(1)"), None);
}

#[test]
fn state_machine_flushes_on_window_title_switch_and_skips_sensitive_titles() {
    let mut env = MockEnv::new();
    env.is_cjk_ime = false;
    let mut sink = RecordingSink::default();
    let mut sm = InputStateMachine::new(KeyMemoConfig::default());

    // 1. Type in Chat A
    env.window_title = Some("Project Alpha".to_string());
    for ch in "hello".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(0), ch.to_string()), &mut env, &mut sink);
    }

    // 2. Switch to Chat B in same app -> automatically flushes Chat A with window_switch!
    env.window_title = Some("Project Beta".to_string());
    for ch in "world".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(0), ch.to_string()), &mut env, &mut sink);
    }
    sm.flush_all("manual", &mut env, &mut sink);

    assert_eq!(sink.flushed.len(), 2);
    assert_eq!(sink.flushed[0].edited, "hello");
    assert_eq!(sink.flushed[0].window_title.as_deref(), Some("Project Alpha"));
    assert_eq!(sink.flushed[0].reason, "window_switch");
    assert_eq!(sink.flushed[1].edited, "world");
    assert_eq!(sink.flushed[1].window_title.as_deref(), Some("Project Beta"));

    // 3. Sensitive title (Incognito / 无痕) MUST be skipped completely
    env.window_title = Some("Bank Login - Incognito".to_string());
    for ch in "secret".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(0), ch.to_string()), &mut env, &mut sink);
    }
    sm.flush_all("manual", &mut env, &mut sink);
    assert_eq!(sink.flushed.len(), 2);
}

#[test]
fn vault_search_and_markdown_export_include_window_title() {
    let tmp = TempDir::new().unwrap();
    let vault_dir = tmp.path().join("vault");
    let (writer, reader) =
        init_vault_with_params(&vault_dir, "ctx-pw", KdfParams::fast_for_tests()).unwrap();

    let mut e = MemoEntry::new("Google Chrome", "com.google.Chrome", "太贵了", "太贵了", false, "enter")
        .with_context(
            Some("杭州东站附近酒店 - 携程".to_string()),
            Some("https://hotels.example.com/hangzhou?token=abc".to_string()),
        );
    e.day_key = "2026-12-24".to_string();
    writer.append(&e).unwrap();

    // Search by window title finds the short entry!
    let hits = reader.search("杭州东站", None, 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].edited_text, "太贵了");
    assert_eq!(hits[0].context_url.as_deref(), Some("https://hotels.example.com/hangzhou"));

    // Markdown export renders App · WindowTitle anchor
    let md = Exporter::to_markdown("2026-12-24", &hits, false);
    assert!(md.contains("`[Google Chrome · 杭州东站附近酒店 - 携程]` 太贵了"));
}

#[test]
fn state_machine_splits_non_activating_overlay_like_raycast_and_flushes_pending_english() {
    let mut env = MockEnv::new();
    env.is_cjk_ime = true;
    env.app_name = "Notes".to_string();
    env.bundle_id = "com.apple.Notes".to_string();
    env.window_title = Some("Daily Draft".to_string());
    let mut sink = RecordingSink::default();
    let mut sm = InputStateMachine::new(KeyMemoConfig::default());

    // 1. Type "abc" in Notes (still sitting in pending_english before 30ms timer fires)
    for ch in "abc".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
    }

    // 2. Press Opt+Space to summon Raycast (must flush pending_english under Notes FIRST!)
    let mut opt_space = KeyInputEvent::simple(KeyCode::Space, " ");
    opt_space.is_alt = true;
    sm.handle_key_down(&opt_space, &mut env, &mut sink);

    // 3. Focus moves to Raycast floating panel (even though NSWorkspace frontmost stays Notes)
    env.is_cjk_ime = false;
    env.app_name = "Raycast".to_string();
    env.bundle_id = "com.raycast.macos".to_string();
    env.window_title = Some("Raycast".to_string());
    for ch in "calc".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
    }

    // 4. Press Escape to dismiss Raycast and return focus to Notes
    sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Escape, ""), &mut env, &mut sink);
    env.app_name = "Notes".to_string();
    env.bundle_id = "com.apple.Notes".to_string();
    env.window_title = Some("Daily Draft".to_string());
    for ch in "done".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
    }
    sm.flush_all("manual", &mut env, &mut sink);

    assert_eq!(sink.flushed.len(), 3);
    assert_eq!(sink.flushed[0].app_name, "Notes");
    assert_eq!(sink.flushed[0].edited, "abc");
    assert_eq!(sink.flushed[1].app_name, "Raycast");
    assert_eq!(sink.flushed[1].app_bundle_id, "com.raycast.macos");
    assert_eq!(sink.flushed[1].edited, "calc");
    assert_eq!(sink.flushed[2].app_name, "Notes");
    assert_eq!(sink.flushed[2].edited, "done");
}

#[test]
fn state_machine_blocks_blacklisted_overlay_and_system_auth_agents() {
    let mut env = MockEnv::new();
    env.is_cjk_ime = false;
    env.app_name = "Notes".to_string();
    env.bundle_id = "com.apple.Notes".to_string();
    let mut sink = RecordingSink::default();
    // Even if user clears custom blacklist, system auth agents must still be skipped unconditionally.
    let mut cfg = KeyMemoConfig::default();
    let mut sm = InputStateMachine::new(cfg.clone());

    for ch in "before".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
    }

    // Focus moves to 1Password Quick Access overlay
    env.app_name = "1Password".to_string();
    env.bundle_id = "com.1password.1password".to_string();
    for ch in "bank".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
    }

    // Focus moves to macOS SecurityAgent / CoreAuthUI (even with empty custom blacklist)
    cfg.excluded_apps.clear();
    sm.config = cfg;
    env.app_name = "SecurityAgent".to_string();
    env.bundle_id = "com.apple.SecurityAgent".to_string();
    for ch in "adminpass".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
    }
    env.app_name = "CoreAuthUI".to_string();
    env.bundle_id = "com.apple.CoreAuthUI".to_string();
    for ch in "pin".chars() {
        sm.handle_key_down(&KeyInputEvent::simple(KeyCode::Other(1), ch.to_string()), &mut env, &mut sink);
    }

    sm.flush_all("manual", &mut env, &mut sink);
    assert_eq!(sink.flushed.len(), 1);
    assert_eq!(sink.flushed[0].app_name, "Notes");
    assert_eq!(sink.flushed[0].edited, "before");
    assert_eq!(sm.stats.blacklist_skips, 4 + 9 + 3);
}

#[test]
fn focus_changing_key_and_system_auth_helpers_cover_key_cases() {
    use keymemo_core::{is_focus_changing_key, is_system_auth_app};

    assert!(is_focus_changing_key(&KeyInputEvent::simple(KeyCode::Tab, "\t")));
    assert!(is_focus_changing_key(&KeyInputEvent::simple(KeyCode::Escape, "")));
    assert!(is_focus_changing_key(&KeyInputEvent::simple(KeyCode::Return, "\r")));

    let mut opt_space = KeyInputEvent::simple(KeyCode::Space, " ");
    opt_space.is_alt = true;
    assert!(is_focus_changing_key(&opt_space));

    let mut cmd_tab = KeyInputEvent::simple(KeyCode::Tab, "\t");
    cmd_tab.is_primary_mod = true;
    assert!(is_focus_changing_key(&cmd_tab));

    assert!(!is_focus_changing_key(&KeyInputEvent::simple(KeyCode::Other(0), "a")));
    assert!(!is_focus_changing_key(&KeyInputEvent::simple(KeyCode::Space, " ")));
    assert!(!is_focus_changing_key(&KeyInputEvent::simple(KeyCode::Backspace, "")));

    assert!(is_system_auth_app("com.apple.SecurityAgent", "SecurityAgent"));
    assert!(is_system_auth_app("com.apple.CoreAuthUI", "CoreAuthUI"));
    assert!(!is_system_auth_app("com.raycast.macos", "Raycast"));
}


