use crate::capture::{CaptureBackend, CaptureCallbacks, CaptureStatus, PermissionState};
use crate::models::KeyMemoConfig;

/// Linux capture backend scaffold.
/// Planned implementation: X11 XRecord + AT-SPI or Fcitx5/IBus plugin bridge.
/// Vault encryption, search, export, and CLI are already 100% functional on Linux.
pub struct LinuxCaptureBackend {
    status: CaptureStatus,
}

impl LinuxCaptureBackend {
    pub fn new() -> Self {
        Self {
            status: CaptureStatus::UnsupportedPlatform {
                message: "Linux 后台采集适配器开发中（Vault 加解密、时间轴、搜索和 CLI 已完全支持）。".to_string(),
            },
        }
    }
}

impl CaptureBackend for LinuxCaptureBackend {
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
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }

    fn status(&self) -> CaptureStatus {
        self.status.clone()
    }
}
