mod crypto;
mod lifecycle;
#[cfg(target_os = "macos")]
mod macos_backup;
mod operations;
mod schema;
mod storage;
mod vault;

use std::path::PathBuf;
#[cfg(debug_assertions)]
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, State};

use storage::ProcessLock;
use vault::{BackupPreview, VaultService};

#[tauri::command]
fn vault_exists(service: State<'_, VaultService>) -> bool {
    service.exists()
}

#[tauri::command]
fn is_unlocked(service: State<'_, VaultService>) -> bool {
    service.is_unlocked()
}

#[tauri::command]
fn pending_lifecycle_lock(service: State<'_, VaultService>) -> Option<String> {
    service.pending_lifecycle_lock()
}

#[tauri::command]
async fn create_vault(
    service: State<'_, VaultService>,
    master_password: String,
    initial_payload: String,
) -> Result<(), String> {
    service.create(master_password, initial_payload).await
}

#[tauri::command]
async fn unlock_vault(
    _app: AppHandle,
    service: State<'_, VaultService>,
    master_password: String,
) -> Result<String, String> {
    let payload = service.unlock(master_password).await?;
    #[cfg(debug_assertions)]
    schedule_e2e_lifecycle_test();
    Ok(payload)
}

#[tauri::command]
fn save_vault(service: State<'_, VaultService>, payload: String) -> Result<(), String> {
    service.save(payload)
}

#[tauri::command]
fn lock_vault(service: State<'_, VaultService>) -> Result<(), String> {
    service.lock()
}

#[tauri::command]
fn cancel_vault_operation(service: State<'_, VaultService>) -> Result<(), String> {
    service.cancel_operation()
}

#[tauri::command]
async fn inspect_backup(
    service: State<'_, VaultService>,
    master_password: String,
    backup_json: String,
) -> Result<BackupPreview, String> {
    service.inspect_backup(master_password, backup_json).await
}

#[tauri::command]
async fn inspect_legacy_backup(
    service: State<'_, VaultService>,
    backup_json: String,
) -> Result<BackupPreview, String> {
    service.inspect_legacy_backup(backup_json).await
}

#[tauri::command]
async fn restore_backup(
    service: State<'_, VaultService>,
    master_password: String,
    backup_json: String,
) -> Result<String, String> {
    service.restore(master_password, backup_json).await
}

#[tauri::command]
async fn restore_legacy_backup(
    service: State<'_, VaultService>,
    new_master_password: String,
    backup_json: String,
) -> Result<String, String> {
    service
        .restore_legacy_backup(new_master_password, backup_json)
        .await
}

#[cfg(target_os = "macos")]
#[tauri::command]
async fn export_backup(
    window: tauri::WebviewWindow,
    service: State<'_, VaultService>,
    payload: String,
    filename: String,
) -> Result<bool, String> {
    let encrypted = service.export(payload)?;
    macos_backup::save(window, filename, encrypted).await
}

#[tauri::command]
async fn change_master_password(
    service: State<'_, VaultService>,
    current_password: String,
    new_password: String,
    payload: String,
) -> Result<(), String> {
    service
        .change_master_password(current_password, new_password, payload)
        .await
}

fn data_directory(app: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    #[cfg(debug_assertions)]
    if let Ok(value) = std::env::var("KEEPER_E2E_DATA_DIR") {
        let path = PathBuf::from(value);
        let temp = std::env::temp_dir();
        if path.is_absolute() && path.starts_with(&temp) {
            return Ok(path);
        }
        return Err(
            "KEEPER_E2E_DATA_DIR must be an absolute path inside the system temporary directory."
                .into(),
        );
    }
    Ok(app.path().app_data_dir()?)
}

#[cfg(debug_assertions)]
fn schedule_e2e_lifecycle_test() {
    static SCHEDULED: AtomicBool = AtomicBool::new(false);

    if std::env::var_os("KEEPER_E2E_DATA_DIR").is_none() {
        return;
    }
    let Ok(delay) = std::env::var("KEEPER_E2E_LIFECYCLE_DELAY_MS") else {
        return;
    };
    let Ok(delay) = delay.parse::<u64>() else {
        return;
    };
    if !(250..=30_000).contains(&delay) || SCHEDULED.swap(true, Ordering::AcqRel) {
        return;
    }

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
        #[cfg(target_os = "macos")]
        lifecycle::trigger_test();
    });
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let directory = data_directory(app.handle())?;
            let process_lock = ProcessLock::acquire(&directory).map_err(std::io::Error::other)?;
            let service = VaultService::new(directory).map_err(std::io::Error::other)?;
            app.manage(process_lock);
            app.manage(service);
            lifecycle::register(app.handle()).map_err(std::io::Error::other)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            vault_exists,
            is_unlocked,
            pending_lifecycle_lock,
            create_vault,
            unlock_vault,
            save_vault,
            lock_vault,
            cancel_vault_operation,
            inspect_backup,
            inspect_legacy_backup,
            restore_backup,
            restore_legacy_backup,
            #[cfg(target_os = "macos")]
            export_backup,
            change_master_password,
        ])
        .build(tauri::generate_context!())
        .expect("error while building InvisPod");

    app.run(|_app_handle, _event| {});
}
