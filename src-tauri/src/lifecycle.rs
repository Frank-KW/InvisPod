#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::{c_char, CStr};
    use std::sync::OnceLock;

    use serde::Serialize;
    use tauri::{AppHandle, Emitter, Manager};

    use crate::vault::VaultService;

    static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();

    #[derive(Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    struct LifecycleLockEvent {
        reason: String,
    }

    unsafe extern "C" {
        fn invispod_register_macos_lifecycle_observers(callback: extern "C" fn(*const c_char));
        #[cfg(debug_assertions)]
        fn invispod_trigger_macos_lifecycle_test();
    }

    extern "C" fn lifecycle_callback(reason: *const c_char) {
        if reason.is_null() {
            return;
        }
        let reason = unsafe { CStr::from_ptr(reason) }
            .to_string_lossy()
            .into_owned();
        let Some(app) = APP_HANDLE.get() else {
            return;
        };
        let service = app.state::<VaultService>();
        if !service.request_lifecycle_lock(reason.clone()) {
            return;
        }
        let _ = app.emit(
            "invispod://lifecycle-lock-requested",
            LifecycleLockEvent { reason },
        );
    }

    pub fn register(app: &AppHandle) -> Result<(), String> {
        APP_HANDLE
            .set(app.clone())
            .map_err(|_| "macOS lifecycle observers were already registered.".to_string())?;
        unsafe { invispod_register_macos_lifecycle_observers(lifecycle_callback) };
        Ok(())
    }

    #[cfg(debug_assertions)]
    pub fn trigger_test() {
        unsafe { invispod_trigger_macos_lifecycle_test() };
    }
}

#[cfg(target_os = "macos")]
pub use macos::register;

#[cfg(all(target_os = "macos", debug_assertions))]
pub use macos::trigger_test;

#[cfg(not(target_os = "macos"))]
pub fn register(_app: &tauri::AppHandle) -> Result<(), String> {
    Ok(())
}
