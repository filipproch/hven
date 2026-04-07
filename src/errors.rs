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
            | Self::StoreLocked => ExitCode::from(1),
        }
    }
}
