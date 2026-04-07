use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{crypto, errors::CliError, locking::StoreLock};

pub const PLAINTEXT_STORE_VERSION: u8 = 1;
const DIR_MODE: u32 = 0o700;
const FILE_MODE: u32 = 0o600;
const APP_QUALIFIER: &str = "";
const APP_ORGANIZATION: &str = "";
const APP_NAME: &str = "hven";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Store {
    pub version: u8,
    pub created_at: String,
    pub updated_at: String,
    pub environments: BTreeMap<String, Environment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Environment {
    pub vars: BTreeMap<String, String>,
}

impl Store {
    pub fn new() -> Self {
        let now = now_rfc3339();
        Self {
            version: PLAINTEXT_STORE_VERSION,
            created_at: now.clone(),
            updated_at: now,
            environments: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), CliError> {
        if self.version != PLAINTEXT_STORE_VERSION {
            return Err(CliError::UnsupportedStoreVersion {
                expected: PLAINTEXT_STORE_VERSION,
                found: self.version,
            });
        }

        parse_timestamp(&self.created_at, "created_at")?;
        parse_timestamp(&self.updated_at, "updated_at")?;

        for (env_name, env) in &self.environments {
            validate_env_name(env_name)?;
            for key in env.vars.keys() {
                validate_key(key)?;
            }
        }

        Ok(())
    }

    pub fn to_plaintext_bytes(&self) -> Result<Vec<u8>, CliError> {
        self.validate()?;
        Ok(serde_json::to_vec_pretty(self)?)
    }

    pub fn from_plaintext_bytes(bytes: &[u8]) -> Result<Self, CliError> {
        let store: Self = serde_json::from_slice(bytes)?;
        store.validate()?;
        Ok(store)
    }

    pub fn encrypt(&self, password: &str) -> Result<Vec<u8>, CliError> {
        let plaintext = self.to_plaintext_bytes()?;
        crypto::encrypt(&plaintext, password)
    }

    pub fn decrypt(bytes: &[u8], password: &str) -> Result<Self, CliError> {
        let plaintext = crypto::decrypt(bytes, password)?;
        Self::from_plaintext_bytes(&plaintext)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorePaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub config_file: PathBuf,
    pub store_file: PathBuf,
    pub lock_file: PathBuf,
}

impl StorePaths {
    pub fn from_system() -> Result<Self, CliError> {
        let dirs = ProjectDirs::from(APP_QUALIFIER, APP_ORGANIZATION, APP_NAME)
            .ok_or_else(|| CliError::Validation("unable to resolve XDG directories".to_string()))?;

        let config_dir = dirs.config_dir().to_path_buf();
        let data_dir = dirs.data_local_dir().to_path_buf();

        Ok(Self {
            config_file: config_dir.join("config.toml"),
            store_file: data_dir.join("store.enc"),
            lock_file: data_dir.join("store.lock"),
            config_dir,
            data_dir,
        })
    }

    pub fn with_store_file(store_file: PathBuf) -> Result<Self, CliError> {
        let data_dir = store_file.parent().ok_or_else(|| {
            CliError::Validation("store path must have a parent directory".to_string())
        })?;
        let config_dir = data_dir.join("config");

        Ok(Self {
            config_file: config_dir.join("config.toml"),
            store_file: store_file.clone(),
            lock_file: data_dir.join("store.lock"),
            config_dir,
            data_dir: data_dir.to_path_buf(),
        })
    }

    pub fn ensure_dirs(&self) -> Result<(), CliError> {
        create_dir_if_missing(&self.config_dir)?;
        create_dir_if_missing(&self.data_dir)?;
        ensure_dir_permissions(&self.config_dir)?;
        ensure_dir_permissions(&self.data_dir)?;
        Ok(())
    }
}

pub fn load_store(paths: &StorePaths, password: &str) -> Result<Store, CliError> {
    ensure_file_permissions(&paths.store_file)?;
    let bytes = fs::read(&paths.store_file).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => CliError::StoreNotInitialized,
        _ => CliError::Io(error),
    })?;
    Store::decrypt(&bytes, password)
}

pub fn write_new_store(paths: &StorePaths, store: &Store, password: &str) -> Result<(), CliError> {
    paths.ensure_dirs()?;
    persist_encrypted_store(&paths.store_file, store.encrypt(password)?)
}

pub fn mutate_store<F>(paths: &StorePaths, password: &str, mutate: F) -> Result<Store, CliError>
where
    F: FnOnce(&mut Store) -> Result<(), CliError>,
{
    paths.ensure_dirs()?;
    let _lock = StoreLock::acquire(&paths.lock_file)?;
    let mut store = load_store(paths, password)?;
    mutate(&mut store)?;
    store.updated_at = now_rfc3339();
    persist_encrypted_store(&paths.store_file, store.encrypt(password)?)?;
    Ok(store)
}

fn persist_encrypted_store(path: &Path, encrypted: Vec<u8>) -> Result<(), CliError> {
    if let Some(parent) = path.parent() {
        create_dir_if_missing(parent)?;
        ensure_dir_permissions(parent)?;
    }

    let temp_name = format!(
        ".{}.tmp-{}",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("store"),
        std::process::id()
    );
    let temp_path = path
        .parent()
        .expect("store path should have a parent")
        .join(temp_name);

    let mut temp = create_secure_file(&temp_path)?;
    temp.write_all(&encrypted)?;
    temp.sync_all()?;
    fs::rename(&temp_path, path)?;

    set_file_mode(path)?;
    let parent = File::open(path.parent().expect("store path should have a parent"))?;
    parent.sync_all()?;
    Ok(())
}

pub fn validate_env_name(name: &str) -> Result<(), CliError> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err(CliError::Validation(
            "environment name must not be empty".to_string(),
        ));
    };

    if !first.is_ascii_alphanumeric() || name.len() > 64 {
        return Err(CliError::Validation(format!(
            "invalid environment name '{name}'"
        )));
    }

    if !chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-')) {
        return Err(CliError::Validation(format!(
            "invalid environment name '{name}'"
        )));
    }

    Ok(())
}

pub fn validate_key(key: &str) -> Result<(), CliError> {
    let mut chars = key.chars();
    let Some(first) = chars.next() else {
        return Err(CliError::Validation("key must not be empty".to_string()));
    };

    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(CliError::Validation(format!("invalid key '{key}'")));
    }

    if !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return Err(CliError::Validation(format!("invalid key '{key}'")));
    }

    Ok(())
}

fn now_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .expect("Rfc3339 timestamp formatting should succeed")
}

fn parse_timestamp(value: &str, field: &str) -> Result<(), CliError> {
    OffsetDateTime::parse(value, &Rfc3339)
        .map(|_| ())
        .map_err(|_| CliError::Validation(format!("{field} must be a valid RFC 3339 timestamp")))
}

fn create_dir_if_missing(path: &Path) -> Result<(), CliError> {
    fs::create_dir_all(path)?;
    set_dir_mode(path)?;
    Ok(())
}

fn create_secure_file(path: &Path) -> Result<File, CliError> {
    let mut options = OpenOptions::new();
    options.create(true).truncate(true).write(true).read(true);
    #[cfg(unix)]
    options.mode(FILE_MODE);
    let file = options.open(path)?;
    set_file_mode(path)?;
    Ok(file)
}

fn ensure_file_permissions(path: &Path) -> Result<(), CliError> {
    if !path.exists() {
        return Err(CliError::StoreNotInitialized);
    }

    #[cfg(unix)]
    {
        let mode = fs::metadata(path)?.permissions().mode() & 0o777;
        if mode & !FILE_MODE != 0 {
            return Err(CliError::InsecurePermissions);
        }
    }

    Ok(())
}

fn ensure_dir_permissions(path: &Path) -> Result<(), CliError> {
    #[cfg(unix)]
    {
        let mode = fs::metadata(path)?.permissions().mode() & 0o777;
        if mode & !DIR_MODE != 0 {
            return Err(CliError::InsecurePermissions);
        }
    }

    Ok(())
}

fn set_dir_mode(path: &Path) -> Result<(), CliError> {
    #[cfg(unix)]
    {
        fs::set_permissions(path, fs::Permissions::from_mode(DIR_MODE))?;
    }
    Ok(())
}

fn set_file_mode(path: &Path) -> Result<(), CliError> {
    #[cfg(unix)]
    {
        fs::set_permissions(path, fs::Permissions::from_mode(FILE_MODE))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    use tempfile::tempdir;

    use super::{
        PLAINTEXT_STORE_VERSION, Store, StorePaths, load_store, mutate_store, validate_env_name,
        validate_key, write_new_store,
    };

    #[test]
    fn new_store_has_version_and_metadata() {
        let store = Store::new();

        assert_eq!(store.version, PLAINTEXT_STORE_VERSION);
        assert!(!store.created_at.is_empty());
        assert_eq!(store.created_at, store.updated_at);
        store.validate().unwrap();
    }

    #[test]
    fn store_encrypts_and_decrypts_roundtrip() {
        let mut store = Store::new();
        store
            .environments
            .entry("work".to_string())
            .or_default()
            .vars
            .insert("OPENAI_API_KEY".to_string(), "secret".to_string());

        let encrypted = store.encrypt("s3cr3t").unwrap();
        let decrypted = Store::decrypt(&encrypted, "s3cr3t").unwrap();

        assert_eq!(decrypted, store);
    }

    #[test]
    fn store_rejects_wrong_plaintext_version() {
        let error = Store::from_plaintext_bytes(
            br#"{"version":2,"created_at":"2026-04-07T12:00:00Z","updated_at":"2026-04-07T12:00:00Z","environments":{}}"#,
        )
        .unwrap_err();

        assert_eq!(error.to_string(), "unsupported store version 2; expected 1");
    }

    #[test]
    fn validates_names_and_keys() {
        validate_env_name("work-prod").unwrap();
        validate_key("OPENAI_API_KEY").unwrap();
        assert!(validate_env_name("bad/name").is_err());
        assert!(validate_key("1INVALID").is_err());
    }

    #[test]
    fn writes_and_reads_store_from_disk() {
        let temp = tempdir().unwrap();
        let paths = StorePaths::with_store_file(temp.path().join("store.enc")).unwrap();
        let store = Store::new();

        write_new_store(&paths, &store, "pw").unwrap();
        let loaded = load_store(&paths, "pw").unwrap();

        assert_eq!(loaded, store);
    }

    #[test]
    fn mutate_store_updates_timestamp_and_persists() {
        let temp = tempdir().unwrap();
        let paths = StorePaths::with_store_file(temp.path().join("store.enc")).unwrap();
        write_new_store(&paths, &Store::new(), "pw").unwrap();

        let updated = mutate_store(&paths, "pw", |store| {
            store
                .environments
                .insert("work".to_string(), Default::default());
            Ok(())
        })
        .unwrap();

        assert!(updated.environments.contains_key("work"));
        let reloaded = load_store(&paths, "pw").unwrap();
        assert!(reloaded.environments.contains_key("work"));
        assert_ne!(reloaded.created_at, reloaded.updated_at);
    }

    #[test]
    fn rejects_insecure_store_permissions() {
        let temp = tempdir().unwrap();
        let paths = StorePaths::with_store_file(temp.path().join("store.enc")).unwrap();
        write_new_store(&paths, &Store::new(), "pw").unwrap();

        #[cfg(unix)]
        fs::set_permissions(&paths.store_file, fs::Permissions::from_mode(0o644)).unwrap();

        let error = load_store(&paths, "pw").unwrap_err();
        assert_eq!(
            error.to_string(),
            "refusing to read store with insecure permissions"
        );
    }

    #[test]
    fn atomic_write_cleans_up_to_single_store_file() {
        let temp = tempdir().unwrap();
        let paths = StorePaths::with_store_file(temp.path().join("store.enc")).unwrap();
        write_new_store(&paths, &Store::new(), "pw").unwrap();
        mutate_store(&paths, "pw", |_| Ok(())).unwrap();

        let files = fs::read_dir(&paths.data_dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();

        assert!(files.contains(&"store.enc".to_string()));
        assert!(!files.iter().any(|name| name.contains(".tmp-")));
    }

    #[test]
    fn new_store_file_has_strict_permissions() {
        let temp = tempdir().unwrap();
        let paths = StorePaths::with_store_file(temp.path().join("store.enc")).unwrap();
        write_new_store(&paths, &Store::new(), "pw").unwrap();

        #[cfg(unix)]
        {
            let mode = fs::metadata(&paths.store_file)
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
    }
}
