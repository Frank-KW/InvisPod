use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use rand::{rngs::OsRng, RngCore};

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

pub struct ProcessLock {
    file: File,
    #[cfg(not(unix))]
    path: PathBuf,
}

impl ProcessLock {
    pub fn acquire(directory: &Path) -> Result<Self, String> {
        secure_directory(directory)?;
        let path = directory.join(".keeper.lock");
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options
            .open(&path)
            .map_err(|error| format!("Could not open InvisPod's process lock: {error}"))?;

        #[cfg(unix)]
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure InvisPod's process lock: {error}"))?;

        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;

            let result = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
            if result != 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::WouldBlock {
                    return Err(
                        "InvisPod is already running for this vault. Use the existing window."
                            .into(),
                    );
                }
                return Err(format!(
                    "Could not acquire InvisPod's process lock: {error}"
                ));
            }
        }

        #[cfg(not(unix))]
        if file.metadata().map_err(|error| error.to_string())?.len() > 0 {
            return Err("InvisPod is already running for this vault.".into());
        }

        file.set_len(0)
            .and_then(|_| file.write_all(std::process::id().to_string().as_bytes()))
            .and_then(|_| file.sync_all())
            .map_err(|error| format!("Could not record InvisPod's process lock: {error}"))?;

        Ok(Self {
            file,
            #[cfg(not(unix))]
            path,
        })
    }
}

impl Drop for ProcessLock {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            let _ = unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
        }
        #[cfg(not(unix))]
        {
            let _ = self.file.set_len(0);
            let _ = fs::remove_file(&self.path);
        }
    }
}

struct TempPath {
    path: PathBuf,
    armed: bool,
}

impl TempPath {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub fn secure_directory(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| format!("Could not create vault directory: {e}"))?;
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|e| format!("Could not secure vault directory: {e}"))?;
    Ok(())
}

pub fn cleanup_stale_files(directory: &Path, vault_name: &str) -> Result<(), String> {
    let temporary_prefix = format!(".{vault_name}.tmp.");
    let previous_prefix = format!(".{vault_name}.previous.");
    for entry in fs::read_dir(directory)
        .map_err(|error| format!("Could not inspect vault directory: {error}"))?
    {
        let entry = entry.map_err(|error| format!("Could not inspect vault directory: {error}"))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if (name.starts_with(&temporary_prefix) || name.starts_with(&previous_prefix))
            && entry
                .file_type()
                .map_err(|error| format!("Could not inspect stale vault file: {error}"))?
                .is_file()
        {
            fs::remove_file(entry.path())
                .map_err(|error| format!("Could not remove stale vault file: {error}"))?;
        }
    }
    Ok(())
}

pub fn read_utf8_limited(path: &Path, max_bytes: usize) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("Could not read vault file: {e}"))?;
    if file
        .metadata()
        .map_err(|e| format!("Could not inspect vault file: {e}"))?
        .len()
        > max_bytes as u64
    {
        return Err("Vault file is too large.".into());
    }
    let mut bytes = Vec::new();
    file.take(max_bytes as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Could not read vault file: {e}"))?;
    if bytes.len() > max_bytes {
        return Err("Vault file is too large.".into());
    }
    String::from_utf8(bytes).map_err(|_| "Vault file is not valid UTF-8.".into())
}

fn temp_candidate(path: &Path, role: &str) -> Result<PathBuf, String> {
    let parent = path.parent().ok_or("Vault path has no parent directory.")?;
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or("Vault path has an invalid file name.")?;
    Ok(parent.join(format!(".{name}.{role}.{:016x}", OsRng.next_u64())))
}

fn create_secure_temp(path: &Path, data: &[u8]) -> Result<TempPath, String> {
    for _ in 0..32 {
        let candidate = temp_candidate(path, "tmp")?;
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);

        match options.open(&candidate) {
            Ok(mut file) => {
                let guard = TempPath::new(candidate);
                file.write_all(data)
                    .and_then(|_| file.flush())
                    .and_then(|_| file.sync_all())
                    .map_err(|e| format!("Could not write temporary vault file: {e}"))?;
                return Ok(guard);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Could not create temporary vault file: {error}")),
        }
    }
    Err("Could not allocate a unique temporary vault file.".into())
}

fn sync_parent(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        let parent = path.parent().ok_or("Vault path has no parent directory.")?;
        File::open(parent)
            .and_then(|file| file.sync_all())
            .map_err(|e| format!("Could not synchronize vault directory: {e}"))?;
    }
    Ok(())
}

fn retain_previous(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let previous = path.with_extension("previous.json");
    for _ in 0..32 {
        let candidate = temp_candidate(path, "previous")?;
        match fs::hard_link(path, &candidate) {
            Ok(()) => {
                let mut guard = TempPath::new(candidate);
                fs::rename(&guard.path, &previous)
                    .map_err(|e| format!("Could not retain the previous vault: {e}"))?;
                guard.disarm();
                sync_parent(path)?;
                return Ok(());
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Could not retain the previous vault: {error}")),
        }
    }
    Err("Could not allocate a previous-vault file.".into())
}

pub fn create_new_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let mut temp = create_secure_temp(path, data)?;
    fs::hard_link(&temp.path, path).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            "A vault already exists on this machine.".to_string()
        } else {
            format!("Could not create vault file: {error}")
        }
    })?;
    fs::remove_file(&temp.path).map_err(|e| format!("Could not finalize vault creation: {e}"))?;
    temp.disarm();
    sync_parent(path)
}

fn replace_atomic_inner<F, G>(
    path: &Path,
    data: &[u8],
    before_replace: F,
    after_replace: G,
) -> Result<(), String>
where
    F: FnOnce() -> Result<(), String>,
    G: FnOnce() -> Result<(), String>,
{
    let mut temp = create_secure_temp(path, data)?;
    retain_previous(path)?;
    before_replace()?;
    fs::rename(&temp.path, path).map_err(|e| format!("Could not replace vault file: {e}"))?;
    temp.disarm();
    after_replace()?;
    sync_parent(path)
}

pub fn replace_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    replace_atomic_inner(path, data, || Ok(()), || Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_directory(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("keeper-{name}-{:016x}", OsRng.next_u64()))
    }

    #[test]
    fn creates_exclusively_without_overwriting() {
        let dir = test_directory("create");
        secure_directory(&dir).unwrap();
        let path = dir.join("vault.json");
        create_new_atomic(&path, b"first").unwrap();
        assert!(create_new_atomic(&path, b"second").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"first");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn replacement_retains_previous_complete_vault() {
        let dir = test_directory("replace");
        secure_directory(&dir).unwrap();
        let path = dir.join("vault.json");
        create_new_atomic(&path, b"old").unwrap();
        replace_atomic(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert_eq!(
            fs::read(path.with_extension("previous.json")).unwrap(),
            b"old"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn failure_before_replacement_preserves_current_vault() {
        let dir = test_directory("failure");
        secure_directory(&dir).unwrap();
        let path = dir.join("vault.json");
        create_new_atomic(&path, b"old").unwrap();
        let result =
            replace_atomic_inner(&path, b"new", || Err("injected failure".into()), || Ok(()));
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert_eq!(
            fs::read(path.with_extension("previous.json")).unwrap(),
            b"old"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_second_process_lock_is_rejected() {
        let dir = test_directory("process-lock");
        let first = ProcessLock::acquire(&dir).unwrap();
        let error = ProcessLock::acquire(&dir).err().unwrap();
        assert!(error.contains("already running"));
        drop(first);
        assert!(ProcessLock::acquire(&dir).is_ok());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn an_existing_process_lock_is_restricted_to_its_owner() {
        let dir = test_directory("process-lock-permissions");
        secure_directory(&dir).unwrap();
        let path = dir.join(".keeper.lock");
        fs::write(&path, b"stale pid").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();

        let lock = ProcessLock::acquire(&dir).unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );

        drop(lock);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn startup_cleanup_removes_only_keeper_temporary_files() {
        let dir = test_directory("cleanup");
        secure_directory(&dir).unwrap();
        fs::write(dir.join(".vault.json.tmp.dead"), b"temporary").unwrap();
        fs::write(dir.join(".vault.json.previous.dead"), b"temporary").unwrap();
        fs::write(dir.join("keep-me.txt"), b"important").unwrap();
        cleanup_stale_files(&dir, "vault.json").unwrap();
        assert!(!dir.join(".vault.json.tmp.dead").exists());
        assert!(!dir.join(".vault.json.previous.dead").exists());
        assert_eq!(fs::read(dir.join("keep-me.txt")).unwrap(), b"important");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn crash_boundaries_leave_a_complete_current_or_previous_vault() {
        const CHILD_ENV: &str = "KEEPER_STORAGE_CRASH_CHILD";
        if let Ok(mode) = std::env::var(CHILD_ENV) {
            let dir = PathBuf::from(std::env::var("KEEPER_STORAGE_CRASH_DIR").unwrap());
            let path = dir.join("vault.json");
            let _ = replace_atomic_inner(
                &path,
                b"new",
                || {
                    if mode == "before" {
                        std::process::abort();
                    }
                    Ok(())
                },
                || {
                    if mode == "after" {
                        std::process::abort();
                    }
                    Ok(())
                },
            );
            unreachable!("child crash hook did not abort");
        }

        for mode in ["before", "after"] {
            let dir = test_directory(&format!("crash-{mode}"));
            secure_directory(&dir).unwrap();
            let path = dir.join("vault.json");
            create_new_atomic(&path, b"old").unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "storage::tests::crash_boundaries_leave_a_complete_current_or_previous_vault",
                    "--nocapture",
                ])
                .env(CHILD_ENV, mode)
                .env("KEEPER_STORAGE_CRASH_DIR", &dir)
                .status()
                .unwrap();
            assert!(!status.success());
            let current = fs::read(&path).unwrap();
            if mode == "before" {
                assert_eq!(current, b"old");
            } else {
                assert_eq!(current, b"new");
            }
            assert_eq!(
                fs::read(path.with_extension("previous.json")).unwrap(),
                b"old"
            );
            cleanup_stale_files(&dir, "vault.json").unwrap();
            assert_eq!(
                fs::read_dir(&dir)
                    .unwrap()
                    .filter_map(Result::ok)
                    .filter(|entry| entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with(".vault.json."))
                    .count(),
                0
            );
            fs::remove_dir_all(&dir).unwrap();
        }
    }
}
