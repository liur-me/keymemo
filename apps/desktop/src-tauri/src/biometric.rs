pub const BIOMETRIC_CANCELLED_CODE: &str = "BIOMETRIC_CANCELLED";

#[derive(Debug)]
pub enum BiometricError {
    Cancelled,
    NotEnabled,
    Failed(String),
}

impl BiometricError {
    pub fn into_command_error(self) -> String {
        match self {
            Self::Cancelled => BIOMETRIC_CANCELLED_CODE.to_string(),
            Self::NotEnabled => "尚未启用触控 ID 解锁".to_string(),
            Self::Failed(msg) => msg,
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::BiometricError;
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int};
    use std::path::Path;
    use zeroize::Zeroizing;

    const SERVICE_NAME: &str = "dev.keymemo.desktop.biometric";
    const ITEM_LABEL: &str = "KeyMemo Touch ID Unlock";

    extern "C" {
        fn keymemo_activate_app();
        fn keymemo_biometric_is_available() -> c_int;
        fn keymemo_biometric_has_secret(service: *const c_char, account: *const c_char) -> c_int;
        fn keymemo_biometric_store_secret(
            service: *const c_char,
            account: *const c_char,
            label: *const c_char,
            reason: *const c_char,
            require_auth: c_int,
            secret: *const u8,
            secret_len: usize,
            err_buf: *mut c_char,
            err_cap: usize,
        ) -> c_int;
        fn keymemo_biometric_retrieve_secret(
            service: *const c_char,
            account: *const c_char,
            reason: *const c_char,
            out_buf: *mut u8,
            out_cap: usize,
            out_len: *mut usize,
            err_buf: *mut c_char,
            err_cap: usize,
        ) -> c_int;
        fn keymemo_biometric_delete_secret(service: *const c_char, account: *const c_char) -> c_int;
    }

    fn account_for_vault(vault_dir: &Path) -> String {
        std::fs::canonicalize(vault_dir)
            .unwrap_or_else(|_| vault_dir.to_path_buf())
            .to_string_lossy()
            .into_owned()
    }

    fn err_from_buf(buf: &[c_char], fallback: &str) -> String {
        let s = unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .trim()
            .to_string();
        if s.is_empty() {
            fallback.to_string()
        } else {
            s
        }
    }

    pub fn activate_app() {
        unsafe { keymemo_activate_app() }
    }

    pub fn is_available() -> bool {
        unsafe { keymemo_biometric_is_available() == 1 }
    }

    pub fn has_secret(vault_dir: &Path) -> bool {
        let Ok(service) = CString::new(SERVICE_NAME) else {
            return false;
        };
        let Ok(account) = CString::new(account_for_vault(vault_dir)) else {
            return false;
        };
        unsafe { keymemo_biometric_has_secret(service.as_ptr(), account.as_ptr()) == 1 }
    }

    pub fn store_passphrase(
        vault_dir: &Path,
        passphrase: &str,
        reason: &str,
        require_auth: bool,
    ) -> Result<(), BiometricError> {
        let service = CString::new(SERVICE_NAME)
            .map_err(|_| BiometricError::Failed("无效的服务名".to_string()))?;
        let account = CString::new(account_for_vault(vault_dir))
            .map_err(|_| BiometricError::Failed("无效的档案路径".to_string()))?;
        let label = CString::new(ITEM_LABEL)
            .map_err(|_| BiometricError::Failed("无效的钥匙串标签".to_string()))?;
        let c_reason = CString::new(reason)
            .map_err(|_| BiometricError::Failed("无效的提示文案".to_string()))?;
        let bytes = passphrase.as_bytes();
        let mut err_buf = [0 as c_char; 512];

        let rc = unsafe {
            keymemo_biometric_store_secret(
                service.as_ptr(),
                account.as_ptr(),
                label.as_ptr(),
                c_reason.as_ptr(),
                if require_auth { 1 } else { 0 },
                bytes.as_ptr(),
                bytes.len(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };

        match rc {
            0 => Ok(()),
            2 => Err(BiometricError::Cancelled),
            _ => Err(BiometricError::Failed(err_from_buf(
                &err_buf,
                "保存触控 ID 解锁信息失败",
            ))),
        }
    }

    pub fn retrieve_passphrase(
        vault_dir: &Path,
        reason: &str,
    ) -> Result<Zeroizing<String>, BiometricError> {
        let service = CString::new(SERVICE_NAME)
            .map_err(|_| BiometricError::Failed("无效的服务名".to_string()))?;
        let account = CString::new(account_for_vault(vault_dir))
            .map_err(|_| BiometricError::Failed("无效的档案路径".to_string()))?;
        let c_reason = CString::new(reason)
            .map_err(|_| BiometricError::Failed("无效的提示文案".to_string()))?;

        let mut out_buf = Zeroizing::new(vec![0u8; 4096]);
        let mut out_len: usize = 0;
        let mut err_buf = [0 as c_char; 512];

        let rc = unsafe {
            keymemo_biometric_retrieve_secret(
                service.as_ptr(),
                account.as_ptr(),
                c_reason.as_ptr(),
                out_buf.as_mut_ptr(),
                out_buf.len(),
                &mut out_len,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };

        match rc {
            0 => {
                let slice = &out_buf[..out_len];
                let s = String::from_utf8(slice.to_vec())
                    .map_err(|_| BiometricError::Failed("钥匙串中的口令编码无效".to_string()))?;
                Ok(Zeroizing::new(s))
            }
            2 => Err(BiometricError::Cancelled),
            -2 => Err(BiometricError::NotEnabled),
            _ => Err(BiometricError::Failed(err_from_buf(
                &err_buf,
                "触控 ID 解锁失败",
            ))),
        }
    }

    pub fn delete_passphrase(vault_dir: &Path) -> Result<(), BiometricError> {
        let service = CString::new(SERVICE_NAME)
            .map_err(|_| BiometricError::Failed("无效的服务名".to_string()))?;
        let account = CString::new(account_for_vault(vault_dir))
            .map_err(|_| BiometricError::Failed("无效的档案路径".to_string()))?;
        let rc = unsafe { keymemo_biometric_delete_secret(service.as_ptr(), account.as_ptr()) };
        if rc == 0 {
            Ok(())
        } else {
            Err(BiometricError::Failed("清理钥匙串中的触控 ID 凭证失败".to_string()))
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::BiometricError;
    use std::path::Path;
    use zeroize::Zeroizing;

    pub fn activate_app() {}

    pub fn is_available() -> bool {
        false
    }

    pub fn has_secret(_vault_dir: &Path) -> bool {
        false
    }

    pub fn store_passphrase(
        _vault_dir: &Path,
        _passphrase: &str,
        _reason: &str,
        _require_auth: bool,
    ) -> Result<(), BiometricError> {
        Err(BiometricError::Failed("当前平台暂不支持生物识别解锁".to_string()))
    }

    pub fn retrieve_passphrase(
        _vault_dir: &Path,
        _reason: &str,
    ) -> Result<Zeroizing<String>, BiometricError> {
        Err(BiometricError::Failed("当前平台暂不支持生物识别解锁".to_string()))
    }

    pub fn delete_passphrase(_vault_dir: &Path) -> Result<(), BiometricError> {
        Ok(())
    }
}

pub use platform::{
    activate_app, delete_passphrase, has_secret, is_available, retrieve_passphrase,
    store_passphrase,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn cancelled_error_maps_to_stable_code() {
        assert_eq!(
            BiometricError::Cancelled.into_command_error(),
            BIOMETRIC_CANCELLED_CODE
        );
    }

    #[test]
    fn non_existent_vault_reports_no_biometric_secret() {
        let fake = PathBuf::from("/nonexistent/keymemo-biometric-unit-test-vault");
        assert!(!has_secret(&fake));
    }
}
