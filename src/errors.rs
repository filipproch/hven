use std::{io, process::ExitCode};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CliError {
    #[error("command '{operation}' is not implemented yet")]
    NotImplemented { operation: &'static str },
    #[error("{0}")]
    Usage(String),
    #[error("i/o error: {0}")]
    Io(#[from] io::Error),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("invalid password or corrupted store")]
    InvalidPasswordOrCorruptedStore,
    #[error("unsupported store version {found}; expected {expected}")]
    UnsupportedStoreVersion { expected: u8, found: u8 },
    #[error("invalid store format: {0}")]
    InvalidStoreFormat(&'static str),
    #[error("{0}")]
    Validation(String),
    #[error("store not initialized")]
    StoreNotInitialized,
    #[error("refusing to read store with insecure permissions")]
    InsecurePermissions,
    #[error("store is locked by another process")]
    StoreLocked,
    #[error("environment '{0}' does not exist")]
    EnvironmentNotFound(String),
    #[error("failed to execute '{0}': command not found")]
    CommandNotFound(String),
    #[error("failed to execute '{program}': {message}")]
    CommandExecution { program: String, message: String },
    #[error("store already initialized; pass --force to overwrite")]
    StoreAlreadyInitialized,
    #[error("passwords did not match")]
    PasswordMismatch,
    #[error("environment '{0}' already exists")]
    EnvironmentAlreadyExists(String),
    #[error(
        "environment '{from}' cannot be renamed to '{to}' because the destination already exists"
    )]
    EnvironmentRenameConflict { from: String, to: String },
    #[error("key '{key}' does not exist in environment '{env}'")]
    KeyNotFound { env: String, key: String },
    #[error("operation cancelled")]
    Cancelled,
    #[error("unlock agent unavailable")]
    UnlockAgentUnavailable,
    #[error("failed to connect to unlock agent")]
    UnlockAgentConnectionFailed,
    #[error("environment '{0}' is not unlocked")]
    EnvironmentNotUnlocked(String),
    #[error("unlock expired for environment '{0}'")]
    UnlockExpired(String),
    #[error("unlock invalidated for environment '{0}' because the store changed")]
    UnlockInvalidated(String),
}

impl CliError {
    pub fn not_implemented(operation: &'static str) -> Self {
        Self::NotImplemented { operation }
    }

    pub fn exit_code(&self) -> ExitCode {
        match self {
            Self::Usage(_) => ExitCode::from(2),
            Self::NotImplemented { .. }
            | Self::Io(_)
            | Self::Serialization(_)
            | Self::InvalidPasswordOrCorruptedStore
            | Self::UnsupportedStoreVersion { .. }
            | Self::InvalidStoreFormat(_)
            | Self::Validation(_)
            | Self::StoreNotInitialized
            | Self::InsecurePermissions
            | Self::StoreLocked
            | Self::EnvironmentNotFound(_)
            | Self::CommandExecution { .. }
            | Self::StoreAlreadyInitialized
            | Self::PasswordMismatch
            | Self::EnvironmentAlreadyExists(_)
            | Self::EnvironmentRenameConflict { .. }
            | Self::KeyNotFound { .. }
            | Self::Cancelled
            | Self::UnlockAgentUnavailable
            | Self::UnlockAgentConnectionFailed
            | Self::EnvironmentNotUnlocked(_)
            | Self::UnlockExpired(_)
            | Self::UnlockInvalidated(_) => ExitCode::from(1),
            Self::CommandNotFound(_) => ExitCode::from(127),
        }
    }
}
