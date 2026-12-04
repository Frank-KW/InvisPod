use std::ffi::{c_char, c_int, c_void, CString};

use tauri::WebviewWindow;
use tokio::sync::oneshot;

type SaveResult = Result<bool, String>;

unsafe extern "C" {
    fn invispod_save_encrypted_backup(
        window: *mut c_void,
        filename: *const c_char,
        bytes: *const u8,
        length: usize,
        context: *mut c_void,
        completion: extern "C" fn(*mut c_void, c_int),
    );
}

extern "C" fn complete_save(context: *mut c_void, status: c_int) {
    // AppKit invokes this once. Recover the sender handed to the native save call.
    let sender = unsafe { Box::from_raw(context.cast::<oneshot::Sender<SaveResult>>()) };
    let result = match status {
        1 => Ok(true),
        0 => Ok(false),
        _ => Err("Could not save the encrypted backup. Try choosing another folder.".into()),
    };
    let _ = sender.send(result);
}

pub async fn save(window: WebviewWindow, filename: String, encrypted: String) -> SaveResult {
    let filename = CString::new(filename).map_err(|_| "The backup filename is invalid.")?;
    let (sender, receiver) = oneshot::channel::<SaveResult>();
    let source = window.clone();
    window
        .run_on_main_thread(move || {
            let Ok(native_window) = source.ns_window() else {
                let _ = sender.send(Err("Could not open the backup save dialog.".into()));
                return;
            };

            // The native function copies the filename and bytes before it returns.
            unsafe {
                invispod_save_encrypted_backup(
                    native_window,
                    filename.as_ptr(),
                    encrypted.as_ptr(),
                    encrypted.len(),
                    Box::into_raw(Box::new(sender)).cast(),
                    complete_save,
                );
            }
        })
        .map_err(|_| "Could not open the backup save dialog.")?;

    receiver
        .await
        .map_err(|_| "The backup save dialog did not complete.")?
}
