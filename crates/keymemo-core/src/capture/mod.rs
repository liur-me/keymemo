use crate::models::{KeyMemoConfig, MemoEntry};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub mod ime;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod linux;

pub use ime::{ImeAdapterRegistry, ImeCandidateAdapter, WeTypeAdapter};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum CaptureStatus {
    Running {
        ime_pid: i32,
    },
    Paused,
    PermissionRequired {
        accessibility_granted: bool,
        input_monitoring_granted: bool,
    },
    UnsupportedPlatform {
        message: String,
    },
    Failed {
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionState {
    pub accessibility_granted: bool,
    pub input_monitoring_granted: bool,
}

impl PermissionState {
    pub fn all_granted(&self) -> bool {
        self.accessibility_granted && self.input_monitoring_granted
    }
}

pub struct CaptureCallbacks {
    pub on_entry: Arc<dyn Fn(MemoEntry) + Send + Sync>,
    pub on_secure_input: Arc<dyn Fn(bool) + Send + Sync>,
    pub on_status: Arc<dyn Fn(CaptureStatus) + Send + Sync>,
    pub on_system_lock: Arc<dyn Fn() + Send + Sync>,
}

/// Cross-platform capture controller trait.
/// Platform-specific adapters live under `capture/{macos,windows,linux}.rs`.
pub trait CaptureBackend: Send {
    fn start(&mut self, config: KeyMemoConfig, callbacks: CaptureCallbacks) -> CaptureStatus;
    fn stop(&mut self);
    fn set_paused(&mut self, paused: bool);
    fn update_config(&mut self, config: KeyMemoConfig);
    fn check_permissions(&self) -> PermissionState;
    fn request_permissions(&self);
    fn open_permission_settings(&self, kind: &str);
    fn reveal_path(&self, path: &str);
    fn status(&self) -> CaptureStatus;
}

pub fn create_platform_capture() -> Box<dyn CaptureBackend> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacCaptureBackend::new())
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsCaptureBackend::new())
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxCaptureBackend::new())
    }
}
