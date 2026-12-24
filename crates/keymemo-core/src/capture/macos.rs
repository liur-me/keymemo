use crate::candidate::{CandidateSnapshot, Point, RawAxNode, Rect};
use crate::capture::{
    CaptureBackend, CaptureCallbacks, CaptureStatus, ImeAdapterRegistry, ImeCandidateAdapter,
    PermissionState,
};
use crate::editor::{is_low_value_noise_line, FlushedLine};
use crate::engine::{
    EngineEnvironment, InputStateMachine, KeyCode, KeyInputEvent, OutputSink, TimerKind,
};
use crate::models::{sanitize_context_url, sanitize_window_title, KeyMemoConfig, MemoEntry};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Instant;

#[repr(C)]
struct KmRawAxNodeC {
    role: *const c_char,
    description: *const c_char,
    value: *const c_char,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

type KmAxWindowVisitorFn = extern "C" fn(
    ctx: *mut c_void,
    win_x: f64,
    win_y: f64,
    win_w: f64,
    win_h: f64,
    nodes: *const KmRawAxNodeC,
    node_count: usize,
) -> bool;

type KmKeyDownFn = extern "C" fn(
    ctx: *mut c_void,
    keycode: u16,
    utf8_chars: *const c_char,
    is_shift: bool,
    is_cmd: bool,
    is_ctrl: bool,
    is_opt: bool,
);
type KmMouseDownFn = extern "C" fn(ctx: *mut c_void, x: f64, y: f64);
type KmAxNotifyFn = extern "C" fn(ctx: *mut c_void);

extern "C" {
    fn km_macos_init_workspace_cache();
    fn km_macos_get_frontmost_app(
        name_buf: *mut c_char,
        name_cap: usize,
        bid_buf: *mut c_char,
        bid_cap: usize,
    );
    fn km_macos_get_frontmost_window_context(
        title_buf: *mut c_char,
        title_cap: usize,
        url_buf: *mut c_char,
        url_cap: usize,
    );
    fn km_macos_get_input_source_id(buf: *mut c_char, cap: usize);
    fn km_macos_get_pid_for_bundle(bundle_id: *const c_char) -> i32;
    fn km_macos_is_secure_input_enabled() -> bool;
    fn km_macos_is_focused_secure_field() -> bool;
    fn km_macos_take_sleep_flag() -> bool;
    fn km_macos_take_lock_flag() -> bool;
    fn km_macos_get_clipboard_string(buf: *mut c_char, cap: usize) -> i32;
    fn km_macos_check_permissions(ax_out: *mut bool, input_out: *mut bool);
    fn km_macos_request_permissions();
    fn km_macos_open_accessibility_settings();
    fn km_macos_open_input_monitoring_settings();
    fn km_macos_reveal_in_finder(path: *const c_char);

    fn km_macos_scan_ax_windows(
        pid: i32,
        ctx: *mut c_void,
        visitor: KmAxWindowVisitorFn,
    ) -> i32;

    fn km_capture_session_create(
        ctx: *mut c_void,
        on_key_down: KmKeyDownFn,
        on_mouse_down: KmMouseDownFn,
        on_ax_notify: KmAxNotifyFn,
    ) -> *mut c_void;
    fn km_capture_session_attach_ax(session_ptr: *mut c_void, pid: i32) -> bool;
    fn km_capture_session_detach_ax(session_ptr: *mut c_void);
    fn km_capture_session_run_once(max_wait_secs: f64);
    fn km_capture_session_wake();
    fn km_capture_session_destroy(session_ptr: *mut c_void);
}

enum ControlMsg {
    SetPaused(bool),
    UpdateConfig(KeyMemoConfig),
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum InternalTimer {
    Engine(TimerKind),
    AxTrailingRefresh,
    AxHeartbeat,
}

struct ScanVisitorCtx<'a> {
    now: f64,
    adapter: &'a dyn ImeCandidateAdapter,
    result: Option<CandidateSnapshot>,
}

extern "C" fn scan_window_visitor(
    ctx: *mut c_void,
    win_x: f64,
    win_y: f64,
    win_w: f64,
    win_h: f64,
    nodes_ptr: *const KmRawAxNodeC,
    node_count: usize,
) -> bool {
    if ctx.is_null() || nodes_ptr.is_null() || node_count == 0 {
        return false;
    }
    let state = unsafe { &mut *(ctx as *mut ScanVisitorCtx<'_>) };
    let slice = unsafe { std::slice::from_raw_parts(nodes_ptr, node_count) };
    let mut nodes = Vec::with_capacity(node_count);
    for n in slice {
        nodes.push(RawAxNode {
            role: cstr_to_string(n.role),
            description: cstr_to_string(n.description),
            value: cstr_to_string(n.value),
            frame: Rect::new(n.x, n.y, n.width, n.height),
        });
    }
    let win_frame = Rect::new(win_x, win_y, win_w, win_h);
    if let Some(snap) = state.adapter.parse_window(win_frame, &nodes, state.now) {
        state.result = Some(snap);
        true
    } else {
        false
    }
}

fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

fn current_input_source_id() -> String {
    let mut buf = [0 as c_char; 256];
    unsafe { km_macos_get_input_source_id(buf.as_mut_ptr(), buf.len()) };
    cstr_to_string(buf.as_ptr())
}

fn pid_for_bundle(bundle_id: &str) -> i32 {
    let Ok(c) = CString::new(bundle_id) else {
        return 0;
    };
    unsafe { km_macos_get_pid_for_bundle(c.as_ptr()) }
}

#[derive(Default)]
struct WindowContextCache {
    fetched_at: f64,
    app_bundle_id: String,
    window_title: Option<String>,
    context_url: Option<String>,
}

struct MacLiveEnv {
    start_instant: Instant,
    session_ptr: *mut c_void,
    ime_registry: ImeAdapterRegistry,
    attached_pid: i32,
    active_snapshot: Option<CandidateSnapshot>,
    window_closed_at: Option<f64>,
    last_notify_refresh: f64,
    timers: HashMap<InternalTimer, f64>,
    /// Short 80ms cache for `AXFocusedUIElement == AXSecureTextField` fallback check.
    focused_secure_cache: Cell<(f64, bool)>,
    /// Short 150ms cache for focused window title & sanitized URL (invalidated on app switch / click).
    window_ctx_cache: RefCell<WindowContextCache>,
}

impl MacLiveEnv {
    fn new() -> Self {
        Self {
            start_instant: Instant::now(),
            session_ptr: std::ptr::null_mut(),
            ime_registry: ImeAdapterRegistry::new(),
            attached_pid: 0,
            active_snapshot: None,
            window_closed_at: None,
            last_notify_refresh: 0.0,
            timers: HashMap::new(),
            focused_secure_cache: Cell::new((-1.0, false)),
            window_ctx_cache: RefCell::new(WindowContextCache {
                fetched_at: -1.0,
                ..Default::default()
            }),
        }
    }

    fn invalidate_window_context_cache(&self) {
        self.window_ctx_cache.borrow_mut().fetched_at = -1.0;
    }

    fn resolve_window_context(&self) -> (Option<String>, Option<String>) {
        let now = self.now_secs();
        let bid = self.frontmost_app_bundle_id();
        {
            let cache = self.window_ctx_cache.borrow();
            if cache.fetched_at >= 0.0 && now - cache.fetched_at < 0.15 && cache.app_bundle_id == bid {
                return (cache.window_title.clone(), cache.context_url.clone());
            }
        }
        let mut title_buf = [0 as c_char; 512];
        let mut url_buf = [0 as c_char; 1024];
        unsafe {
            km_macos_get_frontmost_window_context(
                title_buf.as_mut_ptr(),
                title_buf.len(),
                url_buf.as_mut_ptr(),
                url_buf.len(),
            );
        }
        let raw_title = cstr_to_string(title_buf.as_ptr());
        let raw_url = cstr_to_string(url_buf.as_ptr());
        let window_title = sanitize_window_title(&raw_title);
        let context_url = sanitize_context_url(&raw_url);
        {
            let mut cache = self.window_ctx_cache.borrow_mut();
            cache.fetched_at = now;
            cache.app_bundle_id = bid;
            cache.window_title = window_title.clone();
            cache.context_url = context_url.clone();
        }
        (window_title, context_url)
    }

    fn now_secs(&self) -> f64 {
        self.start_instant.elapsed().as_secs_f64()
    }

    /// Resolves the currently active IME adapter (matching TIS input source ID, or falling
    /// back to the first running registered IME process so candidate popups are never missed).
    fn resolve_active_ime(&self) -> Option<(usize, i32)> {
        let source_id = current_input_source_id();
        for (idx, adapter) in self.ime_registry.adapters().iter().enumerate() {
            if adapter.matches_input_source(&source_id) {
                let pid = pid_for_bundle(adapter.process_bundle_id());
                if pid > 0 {
                    return Some((idx, pid));
                }
            }
        }
        for (idx, adapter) in self.ime_registry.adapters().iter().enumerate() {
            let pid = pid_for_bundle(adapter.process_bundle_id());
            if pid > 0 {
                return Some((idx, pid));
            }
        }
        None
    }

    fn attach_ax_if_needed(&mut self) -> Option<(usize, i32)> {
        let Some((adapter_idx, pid)) = self.resolve_active_ime() else {
            if self.attached_pid != 0 && !self.session_ptr.is_null() {
                unsafe { km_capture_session_detach_ax(self.session_ptr) };
                self.attached_pid = 0;
            }
            return None;
        };
        if pid != self.attached_pid && !self.session_ptr.is_null() {
            if unsafe { km_capture_session_attach_ax(self.session_ptr, pid) } {
                self.attached_pid = pid;
            }
        }
        Some((adapter_idx, pid))
    }

    fn mark_window_missing(&mut self) {
        if self.active_snapshot.is_some() && self.window_closed_at.is_none() {
            self.window_closed_at = Some(self.now_secs());
        }
    }

    fn schedule_internal(&mut self, timer: InternalTimer, delay_secs: f64) {
        let fire_at = self.now_secs() + delay_secs.max(0.001);
        self.timers.insert(timer, fire_at);
    }

    fn cancel_internal(&mut self, timer: InternalTimer) {
        self.timers.remove(&timer);
    }

    fn next_wait_secs(&self) -> f64 {
        let now = self.now_secs();
        let mut min_wait = 0.25_f64;
        for &fire_at in self.timers.values() {
            let rem = (fire_at - now).max(0.0);
            if rem < min_wait {
                min_wait = rem;
            }
        }
        min_wait
    }

    fn pop_due_timers(&mut self) -> Vec<InternalTimer> {
        let now = self.now_secs();
        let mut due: Vec<(InternalTimer, f64)> = self
            .timers
            .iter()
            .filter(|(_, &fire_at)| fire_at <= now + 0.0005)
            .map(|(&k, &t)| (k, t))
            .collect();
        due.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        for &(k, _) in &due {
            self.timers.remove(&k);
        }
        due.into_iter().map(|(k, _)| k).collect()
    }
}

impl EngineEnvironment for MacLiveEnv {
    fn now(&self) -> f64 {
        self.now_secs()
    }

    fn is_secure_input_enabled(&self) -> bool {
        if unsafe { km_macos_is_secure_input_enabled() } {
            return true;
        }
        // Fallback for WKWebView / Chromium / Electron password fields that do not set
        // macOS system Secure Event Input: inspect AXFocusedUIElement subrole (cached 80ms).
        let now = self.now_secs();
        let (cached_at, cached_val) = self.focused_secure_cache.get();
        if cached_at >= 0.0 && now - cached_at < 0.08 {
            return cached_val;
        }
        let ax_secure = unsafe { km_macos_is_focused_secure_field() };
        self.focused_secure_cache.set((now, ax_secure));
        ax_secure
    }

    fn is_cjk_ime_active(&self) -> bool {
        let source_id = current_input_source_id();
        self.ime_registry.match_input_source(&source_id).is_some()
    }

    fn frontmost_app_name(&self) -> String {
        let mut name_buf = [0 as c_char; 256];
        unsafe {
            km_macos_get_frontmost_app(
                name_buf.as_mut_ptr(),
                name_buf.len(),
                std::ptr::null_mut(),
                0,
            );
            CStr::from_ptr(name_buf.as_ptr())
                .to_string_lossy()
                .into_owned()
        }
    }

    fn frontmost_app_bundle_id(&self) -> String {
        let mut bid_buf = [0 as c_char; 256];
        unsafe {
            km_macos_get_frontmost_app(
                std::ptr::null_mut(),
                0,
                bid_buf.as_mut_ptr(),
                bid_buf.len(),
            );
            CStr::from_ptr(bid_buf.as_ptr())
                .to_string_lossy()
                .into_owned()
        }
    }

    fn frontmost_window_title(&self) -> Option<String> {
        self.resolve_window_context().0
    }

    fn frontmost_context_url(&self) -> Option<String> {
        self.resolve_window_context().1
    }

    fn clipboard_string(&self) -> Option<String> {
        let mut buf = vec![0 as c_char; 16384];
        let len = unsafe { km_macos_get_clipboard_string(buf.as_mut_ptr(), buf.len()) };
        if len <= 0 {
            return None;
        }
        let s = unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        if s.is_empty() { None } else { Some(s) }
    }

    fn read_candidate_snapshot_sync(&mut self) -> Option<CandidateSnapshot> {
        let Some((adapter_idx, pid)) = self.attach_ax_if_needed() else {
            self.mark_window_missing();
            return None;
        };
        let now = self.now_secs();
        let adapter = self.ime_registry.adapters()[adapter_idx].as_ref();
        let mut ctx = ScanVisitorCtx {
            now,
            adapter,
            result: None,
        };
        let status = unsafe {
            km_macos_scan_ax_windows(
                pid,
                (&mut ctx as *mut ScanVisitorCtx<'_>).cast(),
                scan_window_visitor,
            )
        };
        if status < 0 {
            if !self.session_ptr.is_null() {
                unsafe { km_capture_session_detach_ax(self.session_ptr) };
            }
            self.attached_pid = 0;
            self.mark_window_missing();
            return None;
        }
        if let Some(snap) = ctx.result {
            self.active_snapshot = Some(snap.clone());
            self.window_closed_at = None;
            if !self.timers.contains_key(&InternalTimer::AxHeartbeat) {
                self.schedule_internal(InternalTimer::AxHeartbeat, 0.025);
            }
            Some(snap)
        } else {
            self.mark_window_missing();
            None
        }
    }

    fn resolve_candidate_snapshot_for_key(&mut self) -> Option<CandidateSnapshot> {
        if let Some(fresh) = self.read_candidate_snapshot_sync() {
            return Some(fresh);
        }
        if let Some(cached) = &self.active_snapshot {
            if let Some(closed_at) = self.window_closed_at {
                if self.now_secs() - closed_at < 0.30 {
                    return Some(cached.clone());
                }
            } else {
                return Some(cached.clone());
            }
        }
        None
    }

    fn consume_active_snapshot(&mut self) {
        self.active_snapshot = None;
        self.window_closed_at = None;
        self.cancel_internal(InternalTimer::AxHeartbeat);
    }

    fn schedule(&mut self, kind: TimerKind, delay_secs: f64) {
        self.schedule_internal(InternalTimer::Engine(kind), delay_secs);
    }

    fn cancel(&mut self, kind: TimerKind) {
        self.cancel_internal(InternalTimer::Engine(kind));
    }
}

struct LiveSink {
    callbacks: CaptureCallbacks,
}

impl OutputSink for LiveSink {
    fn on_line_flushed(&mut self, line: FlushedLine) {
        if is_low_value_noise_line(&line) {
            return;
        }
        let entry = MemoEntry::new(
            line.app_name,
            line.app_bundle_id,
            line.edited,
            line.raw,
            line.had_edits,
            line.reason,
        )
        .with_context(line.window_title, line.context_url);
        (self.callbacks.on_entry)(entry);
    }

    fn on_secure_input_changed(&mut self, active: bool) {
        (self.callbacks.on_secure_input)(active);
    }
}

struct ThreadRuntime {
    sm: InputStateMachine,
    env: MacLiveEnv,
    sink: LiveSink,
}

extern "C" fn on_key_down_trampoline(
    ctx: *mut c_void,
    keycode: u16,
    utf8_chars: *const c_char,
    is_shift: bool,
    is_cmd: bool,
    is_ctrl: bool,
    is_opt: bool,
) {
    if ctx.is_null() {
        return;
    }
    let rt = unsafe { &mut *(ctx as *mut ThreadRuntime) };
    let chars = cstr_to_string(utf8_chars);
    let ev = KeyInputEvent {
        key: KeyCode::from_macos_keycode(keycode),
        chars,
        is_shift,
        is_primary_mod: is_cmd,
        is_ctrl,
        is_alt: is_opt,
    };
    let should_refresh_ax = !ev.is_primary_mod
        && !ev.is_ctrl
        && !ev.is_alt
        && (matches!(
            ev.key,
            KeyCode::Backspace
                | KeyCode::Left
                | KeyCode::Right
                | KeyCode::Up
                | KeyCode::Down
                | KeyCode::Tab
                | KeyCode::PageTurnOrPunct
        ) || ev
            .chars
            .chars()
            .next()
            .map(|c| c.is_alphabetic() || c == '\'')
            .unwrap_or(false));
    rt.sm.handle_key_down(&ev, &mut rt.env, &mut rt.sink);
    if should_refresh_ax && rt.env.is_cjk_ime_active() {
        // Proactively refresh candidate AX snapshot 18ms after keyDown so WeType's
        // async candidate paint / fuzzy rerank is captured before the user presses Space.
        rt.env
            .schedule_internal(InternalTimer::AxTrailingRefresh, 0.018);
    }
}

extern "C" fn on_mouse_down_trampoline(ctx: *mut c_void, x: f64, y: f64) {
    if ctx.is_null() {
        return;
    }
    let rt = unsafe { &mut *(ctx as *mut ThreadRuntime) };
    // Reset focused secure field & window context caches on click (user may have switched chat/tab/password field)
    rt.env.focused_secure_cache.set((-1.0, false));
    rt.env.invalidate_window_context_cache();
    rt.sm
        .handle_mouse_down(Point { x, y }, &mut rt.env, &mut rt.sink);
}

extern "C" fn on_ax_notify_trampoline(ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    let rt = unsafe { &mut *(ctx as *mut ThreadRuntime) };
    let now = rt.env.now_secs();
    if now - rt.env.last_notify_refresh >= 0.008 {
        rt.env.last_notify_refresh = now;
        let snap = rt.env.read_candidate_snapshot_sync();
        rt.sm
            .handle_snapshot_update(snap, &mut rt.env, &mut rt.sink);
    }
    rt.env
        .schedule_internal(InternalTimer::AxTrailingRefresh, 0.016);
}

pub struct MacCaptureBackend {
    control_tx: Option<Sender<ControlMsg>>,
    worker: Option<JoinHandle<()>>,
    stop_flag: Arc<AtomicBool>,
    last_status: CaptureStatus,
}

impl MacCaptureBackend {
    pub fn new() -> Self {
        unsafe { km_macos_init_workspace_cache() };
        Self {
            control_tx: None,
            worker: None,
            stop_flag: Arc::new(AtomicBool::new(false)),
            last_status: CaptureStatus::Paused,
        }
    }
}

impl Drop for MacCaptureBackend {
    fn drop(&mut self) {
        self.stop();
    }
}

impl CaptureBackend for MacCaptureBackend {
    fn start(&mut self, config: KeyMemoConfig, callbacks: CaptureCallbacks) -> CaptureStatus {
        let perms = self.check_permissions();
        if !perms.all_granted() {
            self.stop();
            let st = CaptureStatus::PermissionRequired {
                accessibility_granted: perms.accessibility_granted,
                input_monitoring_granted: perms.input_monitoring_granted,
            };
            self.last_status = st.clone();
            return st;
        }

        if self.worker.is_some() {
            return self.last_status.clone();
        }

        let (tx, rx) = mpsc::channel::<ControlMsg>();
        let (ready_tx, ready_rx) = mpsc::channel::<CaptureStatus>();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_flag_bg = stop_flag.clone();

        let handle = thread::Builder::new()
            .name("keymemo-macos-capture".to_string())
            .spawn(move || {
                run_capture_loop(config, callbacks, rx, ready_tx, stop_flag_bg);
            })
            .ok();

        if handle.is_none() {
            let st = CaptureStatus::Failed {
                message: "无法启动采集线程".to_string(),
            };
            self.last_status = st.clone();
            return st;
        }

        let initial_status = ready_rx.recv().unwrap_or(CaptureStatus::Failed {
            message: "采集线程启动异常".to_string(),
        });
        match &initial_status {
            CaptureStatus::Running { .. } | CaptureStatus::Paused => {
                self.control_tx = Some(tx);
                self.worker = handle;
                self.stop_flag = stop_flag;
            }
            _ => {
                if let Some(h) = handle {
                    let _ = h.join();
                }
            }
        }
        self.last_status = initial_status.clone();
        initial_status
    }

    fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(tx) = self.control_tx.take() {
            let _ = tx.send(ControlMsg::Stop);
        }
        unsafe { km_capture_session_wake() };
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        self.last_status = CaptureStatus::Paused;
    }

    fn set_paused(&mut self, paused: bool) {
        if let Some(tx) = &self.control_tx {
            let _ = tx.send(ControlMsg::SetPaused(paused));
            unsafe { km_capture_session_wake() };
        }
        if paused {
            self.last_status = CaptureStatus::Paused;
        } else if self.worker.is_some() {
            let reg = ImeAdapterRegistry::new();
            let pid = reg
                .adapters()
                .iter()
                .find_map(|a| {
                    let p = pid_for_bundle(a.process_bundle_id());
                    if p > 0 { Some(p) } else { None }
                })
                .unwrap_or(0);
            self.last_status = CaptureStatus::Running { ime_pid: pid };
        }
    }

    fn update_config(&mut self, config: KeyMemoConfig) {
        if let Some(tx) = &self.control_tx {
            let _ = tx.send(ControlMsg::UpdateConfig(config));
            unsafe { km_capture_session_wake() };
        }
    }

    fn check_permissions(&self) -> PermissionState {
        let mut ax = false;
        let mut input = false;
        unsafe { km_macos_check_permissions(&mut ax, &mut input) };
        PermissionState {
            accessibility_granted: ax,
            input_monitoring_granted: input,
        }
    }

    fn request_permissions(&self) {
        unsafe { km_macos_request_permissions() };
    }

    fn open_permission_settings(&self, kind: &str) {
        unsafe {
            if kind == "input" {
                km_macos_open_input_monitoring_settings();
            } else {
                km_macos_open_accessibility_settings();
            }
        }
    }

    fn reveal_path(&self, path: &str) {
        if let Ok(c) = CString::new(path) {
            unsafe { km_macos_reveal_in_finder(c.as_ptr()) };
        }
    }

    fn status(&self) -> CaptureStatus {
        self.last_status.clone()
    }
}

fn run_capture_loop(
    config: KeyMemoConfig,
    callbacks: CaptureCallbacks,
    rx: Receiver<ControlMsg>,
    ready_tx: Sender<CaptureStatus>,
    stop_flag: Arc<AtomicBool>,
) {
    let status_cb = callbacks.on_status.clone();
    let lock_cb = callbacks.on_system_lock.clone();
    let mut rt = Box::new(ThreadRuntime {
        sm: InputStateMachine::new(config),
        env: MacLiveEnv::new(),
        sink: LiveSink { callbacks },
    });

    let ctx_ptr: *mut c_void = (&mut *rt as *mut ThreadRuntime).cast();
    let session = unsafe {
        km_capture_session_create(
            ctx_ptr,
            on_key_down_trampoline,
            on_mouse_down_trampoline,
            on_ax_notify_trampoline,
        )
    };
    if session.is_null() {
        let _ = ready_tx.send(CaptureStatus::Failed {
            message: "无法创建 CGEventTap，请确认已在系统设置中授予权限并重启应用。".to_string(),
        });
        return;
    }

    rt.env.session_ptr = session;
    let initial_pid = rt.env.attach_ax_if_needed().map(|(_, p)| p).unwrap_or(0);
    let initial_status = CaptureStatus::Running {
        ime_pid: initial_pid,
    };
    let _ = ready_tx.send(initial_status.clone());
    (status_cb)(initial_status);

    let mut last_reported_pid = initial_pid;

    while !stop_flag.load(Ordering::SeqCst) {
        let wait = rt.env.next_wait_secs();
        unsafe { km_capture_session_run_once(wait) };

        if unsafe { km_macos_take_sleep_flag() } {
            rt.sm.flush_all("sleep", &mut rt.env, &mut rt.sink);
        }
        if unsafe { km_macos_take_lock_flag() } {
            rt.sm.flush_all("screen_lock", &mut rt.env, &mut rt.sink);
            (lock_cb)();
        }

        while let Ok(msg) = rx.try_recv() {
            match msg {
                ControlMsg::SetPaused(paused) => {
                    if paused {
                        rt.sm.flush_all("pause_toggle", &mut rt.env, &mut rt.sink);
                    }
                    rt.sm.is_paused = paused;
                    let st = if paused {
                        CaptureStatus::Paused
                    } else {
                        CaptureStatus::Running {
                            ime_pid: rt.env.attached_pid,
                        }
                    };
                    (status_cb)(st);
                }
                ControlMsg::UpdateConfig(cfg) => {
                    rt.sm.apply_config(cfg);
                }
                ControlMsg::Stop => {
                    stop_flag.store(true, Ordering::SeqCst);
                }
            }
        }
        if stop_flag.load(Ordering::SeqCst) {
            break;
        }

        for timer in rt.env.pop_due_timers() {
            match timer {
                InternalTimer::Engine(kind) => {
                    rt.sm.handle_timer(kind, &mut rt.env, &mut rt.sink);
                }
                InternalTimer::AxTrailingRefresh => {
                    rt.env.last_notify_refresh = rt.env.now_secs();
                    let snap = rt.env.read_candidate_snapshot_sync();
                    rt.sm
                        .handle_snapshot_update(snap, &mut rt.env, &mut rt.sink);
                }
                InternalTimer::AxHeartbeat => {
                    if let Some(snap) = rt.env.read_candidate_snapshot_sync() {
                        rt.sm
                            .handle_snapshot_update(Some(snap), &mut rt.env, &mut rt.sink);
                        rt.env.schedule_internal(InternalTimer::AxHeartbeat, 0.025);
                    }
                }
            }
        }

        let pid = rt.env.attach_ax_if_needed().map(|(_, p)| p).unwrap_or(0);
        if pid != last_reported_pid {
            last_reported_pid = pid;
            if !rt.sm.is_paused {
                (status_cb)(CaptureStatus::Running { ime_pid: pid });
            }
        }
    }

    rt.sm.flush_all("stop", &mut rt.env, &mut rt.sink);
    rt.env.session_ptr = std::ptr::null_mut();
    unsafe { km_capture_session_destroy(session) };
}
