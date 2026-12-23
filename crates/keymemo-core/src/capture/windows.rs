use crate::capture::{CaptureBackend, CaptureCallbacks, CaptureStatus, PermissionState};
use crate::models::KeyMemoConfig;

/// Windows capture backend scaffold.
/// Planned implementation: Win32 `SetWindowsHookEx(WH_KEYBOARD_LL)` + UI Automation / TSF
/// candidate window reader. Vault encryption, search, export, and CLI are already 100%
/// functional on Windows via `keymemo-core`.
pub struct WindowsCaptureBackend {
    status: CaptureStatus,
}

impl WindowsCaptureBackend {
    pub fn new() -> Self {
        Self {
            status: CaptureStatus::UnsupportedPlatform {
                message: "Windows 后台采集适配器开发中（Vault 加解密、时间轴、搜索和 CLI 已完全支持）。".to_string(),
            },
        }
    }
}

impl CaptureBackend for WindowsCaptureBackend {
    fn start(&mut self, _config: KeyMemoConfig, _callbacks: CaptureCallbacks) -> CaptureStatus {
        self.status.clone()
    }

    fn stop(&mut self) {}
    fn set_paused(&mut self, _paused: bool) {}
    fn update_config(&mut self, _config: KeyMemoConfig) {}

    fn check_permissions(&self) -> PermissionState {
        PermissionState {
            accessibility_granted: true,
            input_monitoring_granted: true,
        }
    }

    fn request_permissions(&self) {}
    fn open_permission_settings(&self, _kind: &str) {}

    fn reveal_path(&self, path: &str) {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }

    fn status(&self) -> CaptureStatus {
        self.status.clone()
    }
}
