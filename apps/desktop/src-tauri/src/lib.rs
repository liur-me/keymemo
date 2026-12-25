mod biometric;
mod state;

use keymemo_core::{
    init_vault_with_device, inspect_vault_state, CaptureStatus, DaySummary, DigestPeriod,
    DigestRecord, Exporter, KdfParams, KeyMemoConfig, KeyMemoPaths, MemoEntry, VaultInitState,
    VaultReader,
};
use std::str::FromStr;
use state::{AppOverview, AppState, UnlockedSession};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
#[cfg(not(target_os = "macos"))]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use uuid::Uuid;
use zeroize::Zeroize;

const TRAY_ID: &str = "keymemo-tray";

fn show_main_window(app: &AppHandle) {
    let state = app.state::<Arc<AppState>>();
    state.refresh_biometric_status();
    #[cfg(target_os = "macos")]
    {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
    biometric::activate_app();
    let _ = app.emit("keymemo://window-shown", ());
}

fn hide_and_lock_main_window(app: &AppHandle) {
    let state = app.state::<Arc<AppState>>();
    if state.lock_vault() {
        let _ = app.emit("keymemo://vault-locked", ());
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }
    refresh_tray_menu(app);
}

fn build_tray_menu(app: &AppHandle, overview: &AppOverview) -> tauri::Result<Menu<tauri::Wry>> {
    let status_label = match overview.vault_state {
        VaultInitState::Uninitialized => "○ 待设置主密码".to_string(),
        VaultInitState::CorruptMissingMeta => "⚠ Vault 元数据缺失".to_string(),
        VaultInitState::Initialized => match &overview.capture_status {
            CaptureStatus::Running { .. } => {
                if overview.unlocked {
                    format!("● 无感记录中 · 已解锁（本次 {} 条）", overview.session_captured_count)
                } else {
                    format!("● 无感记录中 · 已锁定（本次 {} 条）", overview.session_captured_count)
                }
            }
            CaptureStatus::Paused => "⏸ 已暂停记录".to_string(),
            CaptureStatus::PermissionRequired { .. } => "⚠ 需要授予系统权限".to_string(),
            CaptureStatus::UnsupportedPlatform { .. } => "ℹ 当前平台仅支持档案查看".to_string(),
            CaptureStatus::Failed { .. } => "⚠ 采集启动失败".to_string(),
        },
    };

    let open_label = if overview.vault_state == VaultInitState::Uninitialized {
        "初始化并设置主密码…"
    } else if overview.unlocked {
        "打开时间轴"
    } else if overview.biometric_available && overview.biometric_enabled {
        "打开时间轴（触控 ID 解锁）"
    } else {
        "打开时间轴（输入密码解锁）"
    };

    let pause_label = if overview.is_paused {
        "恢复后台记录"
    } else {
        "暂停后台记录"
    };

    let status_item = MenuItem::with_id(app, "status", status_label, false, None::<&str>)?;
    let open_item = MenuItem::with_id(app, "open", open_label, true, None::<&str>)?;
    let pause_item = MenuItem::with_id(
        app,
        "toggle_pause",
        pause_label,
        overview.vault_state == VaultInitState::Initialized,
        None::<&str>,
    )?;
    let lock_item = MenuItem::with_id(app, "lock", "立即锁定档案", overview.unlocked, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 KeyMemo", true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &status_item,
            &PredefinedMenuItem::separator(app)?,
            &open_item,
            &pause_item,
            &lock_item,
            &PredefinedMenuItem::separator(app)?,
            &quit_item,
        ],
    )
}

fn refresh_tray_menu(app: &AppHandle) {
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        let state = app_clone.state::<Arc<AppState>>();
        let overview = state.overview();
        if let Some(tray) = app_clone.tray_by_id(TRAY_ID) {
            if let Ok(menu) = build_tray_menu(&app_clone, &overview) {
                let _ = tray.set_menu(Some(menu));
            }
        }
    });
}

fn start_capture_with_events(app: &AppHandle) {
    let state = app.state::<Arc<AppState>>();
    let app_entry = app.clone();
    let app_status = app.clone();
    let app_lock = app.clone();
    state.start_capture_if_ready(
        move |day_key| {
            let _ = app_entry.emit("keymemo://entry-captured", day_key);
            refresh_tray_menu(&app_entry);
        },
        move |status| {
            let _ = app_status.emit("keymemo://capture-status", status);
            refresh_tray_menu(&app_status);
        },
        move || {
            let st = app_lock.state::<Arc<AppState>>();
            if st.lock_vault() {
                let _ = app_lock.emit("keymemo://vault-locked", ());
                refresh_tray_menu(&app_lock);
            }
        },
    );
    refresh_tray_menu(app);
}

fn sync_autostart_with_os(app: &AppHandle, enabled: bool) {
    let mgr = app.autolaunch();
    let current = mgr.is_enabled().unwrap_or(false);
    if enabled && !current {
        let _ = mgr.enable();
    } else if !enabled && current {
        let _ = mgr.disable();
    }
}

// MARK: - Tauri Commands

#[tauri::command]
fn get_overview(state: State<'_, Arc<AppState>>) -> AppOverview {
    state.overview()
}

#[tauri::command]
async fn init_vault_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    passphrase: String,
    enable_autostart: bool,
) -> Result<AppOverview, String> {
    let vault_dir = state.current_vault_dir();
    let device_id = state.current_device_id();
    let (writer, session) = tauri::async_runtime::spawn_blocking(move || {
        let (writer, reader) = init_vault_with_device(
            &vault_dir,
            &passphrase,
            &device_id,
            KdfParams::default(),
        )
        .map_err(|e| e.to_string())?;
        let session = UnlockedSession::from_reader(reader)?;
        Ok::<_, String>((writer, session))
    })
    .await
    .map_err(|e| e.to_string())??;

    state.set_unlocked(writer, session);

    {
        let mut cfg = state.config.lock().unwrap();
        cfg.autostart_enabled = enable_autostart;
        let _ = cfg.save(&KeyMemoPaths::config_file());
    }
    sync_autostart_with_os(&app, enable_autostart);
    start_capture_with_events(&app);

    Ok(state.overview())
}

#[tauri::command]
async fn unlock_vault_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mut passphrase: String,
    enable_biometric: Option<bool>,
) -> Result<AppOverview, String> {
    let vault_dir = state.current_vault_dir();
    let device_id = state.current_device_id();
    let should_enable_bio = enable_biometric.unwrap_or(false);
    let (writer, session) = tauri::async_runtime::spawn_blocking(move || {
        let result = (|| {
            let reader = VaultReader::unlock_with_device(&vault_dir, &passphrase, &device_id)
                .map_err(|e| e.to_string())?;
            if should_enable_bio && biometric::is_available() {
                let _ = biometric::store_passphrase(
                    &vault_dir,
                    &passphrase,
                    "启用触控 ID 快速解锁 KeyMemo",
                    true,
                );
            }
            let writer = reader.writer();
            let session = UnlockedSession::from_reader(reader)?;
            Ok::<_, String>((writer, session))
        })();
        passphrase.zeroize();
        result
    })
    .await
    .map_err(|e| e.to_string())??;

    state.set_unlocked(writer, session);
    state.refresh_biometric_status();
    start_capture_with_events(&app);
    refresh_tray_menu(&app);

    Ok(state.overview())
}

#[tauri::command]
async fn unlock_with_biometric_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<AppOverview, String> {
    if state.is_unlocked() {
        return Ok(state.overview());
    }
    let vault_dir = state.current_vault_dir();
    let device_id = state.current_device_id();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let passphrase = biometric::retrieve_passphrase(&vault_dir, "解锁你的 KeyMemo 本地记忆库")
            .map_err(|e| e.into_command_error())?;
        let reader = match VaultReader::unlock_with_device(&vault_dir, &passphrase, &device_id) {
            Ok(r) => r,
            Err(_) => {
                let _ = biometric::delete_passphrase(&vault_dir);
                return Err(
                    "触控 ID 保存的口令已与当前主密码不一致，请改用主密码解锁后重新开启".to_string(),
                );
            }
        };
        let writer = reader.writer();
        let session = UnlockedSession::from_reader(reader)?;
        Ok::<_, String>((writer, session))
    })
    .await
    .map_err(|e| e.to_string())?;

    let (writer, session) = match result {
        Ok(pair) => pair,
        Err(err) => {
            state.refresh_biometric_status();
            refresh_tray_menu(&app);
            return Err(err);
        }
    };

    state.set_unlocked(writer, session);
    state.refresh_biometric_status();
    start_capture_with_events(&app);
    refresh_tray_menu(&app);

    Ok(state.overview())
}

#[tauri::command]
async fn enable_biometric_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mut passphrase: String,
) -> Result<AppOverview, String> {
    if !biometric::is_available() {
        passphrase.zeroize();
        return Err("当前设备未启用或不支持触控 ID".to_string());
    }
    let vault_dir = state.current_vault_dir();
    let device_id = state.current_device_id();
    tauri::async_runtime::spawn_blocking(move || {
        let result = (|| {
            // Verify passphrase against vault.meta before saving to Keychain.
            let _ = VaultReader::unlock_with_device(&vault_dir, &passphrase, &device_id)
                .map_err(|_| "当前主密码不正确，请核对后重试".to_string())?;
            biometric::store_passphrase(
                &vault_dir,
                &passphrase,
                "验证触控 ID 以启用快速解锁",
                true,
            )
            .map_err(|e| e.into_command_error())
        })();
        passphrase.zeroize();
        result
    })
    .await
    .map_err(|e| e.to_string())??;

    state.refresh_biometric_status();
    state.touch_activity();
    refresh_tray_menu(&app);
    Ok(state.overview())
}

#[tauri::command]
async fn disable_biometric_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<AppOverview, String> {
    let vault_dir = state.current_vault_dir();
    tauri::async_runtime::spawn_blocking(move || {
        biometric::delete_passphrase(&vault_dir).map_err(|e| e.into_command_error())
    })
    .await
    .map_err(|e| e.to_string())??;

    state.refresh_biometric_status();
    state.touch_activity();
    refresh_tray_menu(&app);
    Ok(state.overview())
}

#[tauri::command]
fn lock_vault_cmd(app: AppHandle, state: State<'_, Arc<AppState>>) -> AppOverview {
    state.lock_vault();
    let _ = app.emit("keymemo://vault-locked", ());
    refresh_tray_menu(&app);
    state.overview()
}

#[tauri::command]
async fn change_password_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mut old_passphrase: String,
    mut new_passphrase: String,
) -> Result<(), String> {
    if !state.is_unlocked() {
        old_passphrase.zeroize();
        new_passphrase.zeroize();
        return Err("请先解锁档案后再修改主密码".to_string());
    }
    let vault_dir = state.current_vault_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let result = (|| {
            VaultReader::change_passphrase(&vault_dir, &old_passphrase, &new_passphrase)
                .map_err(|e| e.to_string())?;
            if biometric::has_secret(&vault_dir) {
                if biometric::store_passphrase(
                    &vault_dir,
                    &new_passphrase,
                    "同步新主密码到触控 ID 钥匙串",
                    false,
                )
                .is_err()
                {
                    let _ = biometric::delete_passphrase(&vault_dir);
                }
            }
            Ok::<_, String>(())
        })();
        old_passphrase.zeroize();
        new_passphrase.zeroize();
        result
    })
    .await
    .map_err(|e| e.to_string())??;
    state.refresh_biometric_status();
    state.touch_activity();
    refresh_tray_menu(&app);
    Ok(())
}

#[tauri::command]
fn get_day_summaries(state: State<'_, Arc<AppState>>) -> Result<Vec<DaySummary>, String> {
    state.touch_activity();
    let guard = state.session.lock().unwrap();
    let session = guard
        .as_ref()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    Ok(session.day_summaries())
}

#[tauri::command]
fn get_day_entries(
    state: State<'_, Arc<AppState>>,
    day_key: String,
) -> Result<Vec<MemoEntry>, String> {
    state.touch_activity();
    let guard = state.session.lock().unwrap();
    let session = guard
        .as_ref()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    Ok(session.day_entries(&day_key))
}

#[tauri::command]
fn search_entries(
    state: State<'_, Arc<AppState>>,
    query: String,
    app_filter: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<MemoEntry>, String> {
    state.touch_activity();
    let guard = state.session.lock().unwrap();
    let session = guard
        .as_ref()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    Ok(session.search(&query, app_filter.as_deref(), limit.unwrap_or(200)))
}

#[tauri::command]
fn delete_entry_cmd(
    state: State<'_, Arc<AppState>>,
    day_key: String,
    entry_id: String,
) -> Result<bool, String> {
    state.touch_activity();
    let uuid = Uuid::parse_str(&entry_id).map_err(|e| e.to_string())?;
    let mut guard = state.session.lock().unwrap();
    let session = guard
        .as_mut()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    session.delete_entry(&day_key, uuid)
}

#[tauri::command]
fn delete_day_cmd(state: State<'_, Arc<AppState>>, day_key: String) -> Result<bool, String> {
    state.touch_activity();
    let mut guard = state.session.lock().unwrap();
    let session = guard
        .as_mut()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    session.delete_day(&day_key)
}

#[tauri::command]
fn export_day_cmd(
    state: State<'_, Arc<AppState>>,
    day_key: String,
    format: String,
    include_raw: bool,
) -> Result<String, String> {
    state.touch_activity();
    let guard = state.session.lock().unwrap();
    let session = guard
        .as_ref()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    let entries = session.day_entries(&day_key);
    Ok(match format.as_str() {
        "jsonl" => Exporter::to_jsonl(&entries),
        _ => Exporter::to_markdown(&day_key, &entries, include_raw),
    })
}

#[tauri::command]
fn list_digests_cmd(
    state: State<'_, Arc<AppState>>,
    period: Option<String>,
) -> Result<Vec<DigestRecord>, String> {
    state.touch_activity();
    let parsed = match period.as_deref() {
        Some(s) if !s.trim().is_empty() => {
            Some(DigestPeriod::from_str(s).map_err(|e| e.to_string())?)
        }
        _ => None,
    };
    let mut guard = state.session.lock().unwrap();
    let session = guard
        .as_mut()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    session.list_digests(parsed)
}

#[tauri::command]
fn get_digest_cmd(
    state: State<'_, Arc<AppState>>,
    period: String,
    period_key: String,
) -> Result<Option<DigestRecord>, String> {
    state.touch_activity();
    let p = DigestPeriod::from_str(&period).map_err(|e| e.to_string())?;
    let mut guard = state.session.lock().unwrap();
    let session = guard
        .as_mut()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    session.get_digest(p, &period_key)
}

#[tauri::command]
fn save_digest_cmd(
    state: State<'_, Arc<AppState>>,
    period: String,
    period_key: String,
    title: String,
    content: String,
    tags: Vec<String>,
) -> Result<DigestRecord, String> {
    state.touch_activity();
    let p = DigestPeriod::from_str(&period).map_err(|e| e.to_string())?;
    let mut guard = state.session.lock().unwrap();
    let session = guard
        .as_mut()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    session.save_digest(p, period_key, title, content, tags, Some("manual".to_string()))
}

#[tauri::command]
fn delete_digest_cmd(
    state: State<'_, Arc<AppState>>,
    period: String,
    period_key: String,
) -> Result<bool, String> {
    state.touch_activity();
    let p = DigestPeriod::from_str(&period).map_err(|e| e.to_string())?;
    let mut guard = state.session.lock().unwrap();
    let session = guard
        .as_mut()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    session.delete_digest(p, &period_key)
}

#[tauri::command]
fn search_digests_cmd(
    state: State<'_, Arc<AppState>>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<DigestRecord>, String> {
    state.touch_activity();
    let mut guard = state.session.lock().unwrap();
    let session = guard
        .as_mut()
        .ok_or_else(|| "档案已锁定，请先输入主密码解锁".to_string())?;
    session.search_digests(&query, limit.unwrap_or(50))
}

#[tauri::command]
fn set_paused_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    paused: bool,
) -> AppOverview {
    state.is_paused.store(paused, Ordering::SeqCst);
    state.capture.lock().unwrap().set_paused(paused);
    refresh_tray_menu(&app);
    state.overview()
}

#[tauri::command]
fn update_config_cmd(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mut config: KeyMemoConfig,
) -> Result<AppOverview, String> {
    let existing_device_id = state.current_device_id();
    if config.device_id.trim().is_empty() {
        config.device_id = existing_device_id;
    }
    config
        .save(&KeyMemoPaths::config_file())
        .map_err(|e| e.to_string())?;
    sync_autostart_with_os(&app, config.autostart_enabled);
    {
        let mut cfg_guard = state.config.lock().unwrap();
        *cfg_guard = config.clone();
    }
    state.capture.lock().unwrap().update_config(config);
    refresh_tray_menu(&app);
    Ok(state.overview())
}

#[tauri::command]
fn retry_capture_cmd(app: AppHandle, state: State<'_, Arc<AppState>>) -> AppOverview {
    start_capture_with_events(&app);
    state.overview()
}

#[tauri::command]
fn restart_app_cmd(app: AppHandle, state: State<'_, Arc<AppState>>) {
    state.capture.lock().unwrap().stop();
    state.lock_vault();
    app.restart();
}

#[tauri::command]
fn open_permission_settings_cmd(state: State<'_, Arc<AppState>>, kind: String) {
    let cap = state.capture.lock().unwrap();
    cap.request_permissions();
    cap.open_permission_settings(&kind);
}

#[tauri::command]
fn reveal_vault_cmd(state: State<'_, Arc<AppState>>) {
    let dir = state.current_vault_dir();
    let _ = std::fs::create_dir_all(&dir);
    state
        .capture
        .lock()
        .unwrap()
        .reveal_path(&dir.display().to_string());
}

#[tauri::command]
fn reveal_app_cmd(state: State<'_, Arc<AppState>>) {
    if let Ok(exe) = std::env::current_exe() {
        let target = exe
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
            .unwrap_or(&exe);
        state
            .capture
            .lock()
            .unwrap()
            .reveal_path(&target.display().to_string());
    }
}

pub fn run() {
    let launched_in_background = std::env::args().any(|a| a == "--background");
    let app_state = Arc::new(AppState::new());

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--background"]),
        ))
        .manage(app_state)
        .setup(move |app| {
            let handle = app.handle().clone();
            let state = handle.state::<Arc<AppState>>();

            // Default launch-at-login enabled when configured
            let autostart_enabled = state.config.lock().unwrap().autostart_enabled;
            sync_autostart_with_os(&handle, autostart_enabled);

            // Build system tray / menu bar icon
            let overview = state.overview();
            let menu = build_tray_menu(&handle, &overview)?;
            let tray_icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;

            let mut tray_builder = TrayIconBuilder::with_id(TRAY_ID)
                .menu(&menu)
                .tooltip("KeyMemo · 无感本地加密档案")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "toggle_pause" => {
                        let st = app.state::<Arc<AppState>>();
                        let next = !st.is_paused.load(Ordering::SeqCst);
                        st.is_paused.store(next, Ordering::SeqCst);
                        st.capture.lock().unwrap().set_paused(next);
                        let _ = app.emit("keymemo://overview-changed", ());
                        refresh_tray_menu(app);
                    }
                    "lock" => {
                        let st = app.state::<Arc<AppState>>();
                        st.lock_vault();
                        let _ = app.emit("keymemo://vault-locked", ());
                        refresh_tray_menu(app);
                    }
                    "quit" => {
                        let st = app.state::<Arc<AppState>>();
                        st.capture.lock().unwrap().stop();
                        st.lock_vault();
                        app.exit(0);
                    }
                    _ => {}
                });

            #[cfg(target_os = "macos")]
            {
                tray_builder = tray_builder
                    .icon_templated(tray_icon)
                    .show_menu_on_left_click(true);
            }
            #[cfg(not(target_os = "macos"))]
            {
                tray_builder = tray_builder
                    .icon(tray_icon)
                    .show_menu_on_left_click(false)
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            show_main_window(tray.app_handle());
                        }
                    });
            }
            tray_builder.build(app)?;

            // Immediately begin zero-password background capture using X25519 public key!
            if inspect_vault_state(&state.current_vault_dir()) == VaultInitState::Initialized {
                start_capture_with_events(&handle);
            }

            // If launched at login (--background), stay completely invisible in menu bar;
            // otherwise show Setup or Unlock window so user can set password or view timeline.
            if launched_in_background
                && inspect_vault_state(&state.current_vault_dir()) == VaultInitState::Initialized
            {
                #[cfg(target_os = "macos")]
                {
                    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                }
            } else {
                show_main_window(&handle);
            }

            // Auto-lock watchdog (checks every 15 seconds while unlocked)
            let watch_handle = handle.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(15));
                let st = watch_handle.state::<Arc<AppState>>();
                let timeout_mins = st.config.lock().unwrap().auto_lock_minutes;
                if timeout_mins == 0 || !st.is_unlocked() {
                    continue;
                }
                let elapsed = st.last_unlock_activity.lock().unwrap().elapsed();
                if elapsed >= Duration::from_secs(u64::from(timeout_mins) * 60) {
                    if st.lock_vault() {
                        let _ = watch_handle.emit("keymemo://vault-locked", ());
                        refresh_tray_menu(&watch_handle);
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Closing the window locks & zeroizes the vault and keeps silent tray capture running!
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                hide_and_lock_main_window(window.app_handle());
            }
            // Hot-reload digests when unlocked, or notify locked view to prompt Touch ID on focus.
            WindowEvent::Focused(true) => {
                let st = window.app_handle().state::<Arc<AppState>>();
                if !st.is_unlocked() {
                    let _ = window.app_handle().emit("keymemo://window-focused-locked", ());
                    return;
                }
                let changed = {
                    let mut guard = st.session.lock().unwrap();
                    guard
                        .as_mut()
                        .and_then(|s| s.refresh_digests_if_changed().ok())
                        .unwrap_or(false)
                };
                if changed {
                    let _ = window.app_handle().emit("keymemo://digests-changed", ());
                }
            }
            WindowEvent::Focused(false) => {
                let _ = window.app_handle().emit("keymemo://window-blurred", ());
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_overview,
            init_vault_cmd,
            unlock_vault_cmd,
            unlock_with_biometric_cmd,
            enable_biometric_cmd,
            disable_biometric_cmd,
            lock_vault_cmd,
            change_password_cmd,
            get_day_summaries,
            get_day_entries,
            search_entries,
            delete_entry_cmd,
            delete_day_cmd,
            export_day_cmd,
            list_digests_cmd,
            get_digest_cmd,
            save_digest_cmd,
            delete_digest_cmd,
            search_digests_cmd,
            set_paused_cmd,
            update_config_cmd,
            retry_capture_cmd,
            restart_app_cmd,
            open_permission_settings_cmd,
            reveal_vault_cmd,
            reveal_app_cmd,
        ])
        .build(tauri::generate_context!())
        .expect("error while building KeyMemo")
        .run(|app_handle, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                show_main_window(app_handle);
            }
            if let tauri::RunEvent::ExitRequested { .. } = event {
                let st = app_handle.state::<Arc<AppState>>();
                st.capture.lock().unwrap().stop();
                st.lock_vault();
            }
        });
}
