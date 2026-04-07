use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use fs4::fs_std::FileExt;

use crate::errors::CliError;

#[derive(Debug)]
pub struct StoreLock {
    file: File,
    path: PathBuf,
}

impl StoreLock {
    pub fn acquire(path: &Path) -> Result<Self, CliError> {
        let registry = held_locks();
        let mut held = registry
            .lock()
            .expect("lock registry should not be poisoned");
        if !held.insert(path.to_path_buf()) {
            return Err(CliError::StoreLocked);
        }

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .inspect_err(|_| {
                held.remove(path);
            })?;

        file.try_lock_exclusive().map_err(|_| {
            held.remove(path);
            CliError::StoreLocked
        })?;
        drop(held);

        Ok(Self {
            file,
            path: path.to_path_buf(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for StoreLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
        if let Ok(mut held) = held_locks().lock() {
            held.remove(&self.path);
        }
    }
}

fn held_locks() -> &'static Mutex<HashSet<PathBuf>> {
    static HELD_LOCKS: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    HELD_LOCKS.get_or_init(|| Mutex::new(HashSet::new()))
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::StoreLock;

    #[test]
    fn second_lock_attempt_fails() {
        let temp = tempdir().unwrap();
        let lock_path = temp.path().join("store.lock");

        let _first = StoreLock::acquire(&lock_path).unwrap();
        let error = StoreLock::acquire(&lock_path).unwrap_err();

        assert_eq!(error.to_string(), "store is locked by another process");
    }
}
