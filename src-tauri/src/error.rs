//! Shared error type for the Rust core and its IPC representation.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("database migration failed: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Tauri error: {0}")]
    Tauri(#[from] tauri::Error),
    #[error("archive error: {0}")]
    Archive(#[from] zip::result::ZipError),
    #[error("not a folder or ZIP file: {}", .0.display())]
    UnsupportedSource(PathBuf),
    #[error("no Commander Keen games found")]
    NoGamesFound,
    #[error("already in the library: {0}")]
    AlreadyInLibrary(String),
    #[error("network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("download failed: HTTP {0}")]
    HttpStatus(u16),
    #[error("checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("the download didn't contain what was expected: {0}")]
    UnexpectedContent(String),
    #[error("could not extract archive: {0}")]
    Extract(String),
    #[error("no DOSBox Staging build available for this platform")]
    UnsupportedPlatform,
    #[error("DOSBox is not installed")]
    RuntimeMissing,
    #[error("not a usable DOSBox Staging executable: {0}")]
    InvalidRuntime(String),
    #[error("DOSBox Staging {0} is too old")]
    RuntimeTooOld(String),
    #[error("already in progress")]
    Busy,
    #[error("this game is already running")]
    AlreadyRunning,
    #[error("BloogBase is changing this game's files")]
    ChangingFiles,
    #[error("not found: {0}")]
    NotFound(String),
    #[error("can't store data there: {0}")]
    InvalidLocation(String),
    #[error("invalid setting: {0}")]
    InvalidSetting(String),
    #[error("no Commander Keen mod found")]
    NoModFound,
    #[error("this mod doesn't fit that game: {0}")]
    IncompatibleInstall(String),
    #[error("this mod needs {0}")]
    MissingGame(String),
    #[error("the mod index isn't signed correctly: {0}")]
    BadSignature(String),
    #[error("the mod index from {0} is older than the one in use")]
    OlderIndex(String),
    #[error("not a KeenWiki page link: {0}")]
    NotKeenWikiLink(String),
    #[error("that KeenWiki page doesn't describe a mod")]
    NotAModPage,
    #[error("the download link is dead (HTTP {0})")]
    DeadLink(u16),
    #[error("bigger than {0} bytes")]
    TooLarge(u64),
    #[error("the link leads to a web page, not a download")]
    WebPage,
    #[error("unsupported download: {0}")]
    UnsupportedDownload(String),
    #[error("no saved games found")]
    NoSavesFound,
    #[error("this backup is from another game: {0}")]
    OtherGame(String),
    #[error("the world's files are missing")]
    WorldIncomplete,
    #[error("not enough free space: {needed} bytes needed, {free} free")]
    NotEnoughSpace { needed: u64, free: u64 },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// What the frontend fills into its message for this kind: just the
    /// details where its own text already says what happened, else the
    /// whole message.
    fn detail(&self) -> String {
        match self {
            Error::AlreadyInLibrary(s)
            | Error::MissingGame(s)
            | Error::OtherGame(s)
            | Error::IncompatibleInstall(s)
            | Error::InvalidRuntime(s)
            | Error::RuntimeTooOld(s)
            | Error::InvalidLocation(s)
            | Error::InvalidSetting(s)
            | Error::UnsupportedDownload(s) => s.clone(),
            _ => self.to_string(),
        }
    }

    pub fn kind(&self) -> ErrorKind {
        match self {
            Error::Database(_) | Error::Migration(_) => ErrorKind::Database,
            Error::Io(_) => ErrorKind::Io,
            Error::Tauri(_) => ErrorKind::Internal,
            Error::Archive(_) => ErrorKind::Archive,
            Error::UnsupportedSource(_) => ErrorKind::UnsupportedSource,
            Error::NoGamesFound => ErrorKind::NoGamesFound,
            Error::AlreadyInLibrary(_) => ErrorKind::AlreadyInLibrary,
            Error::Network(_) | Error::HttpStatus(_) => ErrorKind::Network,
            Error::ChecksumMismatch { .. } | Error::UnexpectedContent(_) => {
                ErrorKind::ChecksumMismatch
            }
            Error::Extract(_) => ErrorKind::Archive,
            Error::UnsupportedPlatform => ErrorKind::UnsupportedPlatform,
            Error::RuntimeMissing => ErrorKind::RuntimeMissing,
            Error::InvalidRuntime(_) => ErrorKind::InvalidRuntime,
            Error::RuntimeTooOld(_) => ErrorKind::RuntimeTooOld,
            Error::Busy => ErrorKind::Busy,
            Error::AlreadyRunning => ErrorKind::AlreadyRunning,
            Error::ChangingFiles => ErrorKind::ChangingFiles,
            Error::NotFound(_) => ErrorKind::NotFound,
            Error::InvalidLocation(_) => ErrorKind::InvalidLocation,
            Error::InvalidSetting(_) => ErrorKind::InvalidSetting,
            Error::NoModFound => ErrorKind::NoModFound,
            Error::IncompatibleInstall(_) => ErrorKind::IncompatibleInstall,
            Error::MissingGame(_) => ErrorKind::MissingGame,
            Error::BadSignature(_) => ErrorKind::BadSignature,
            Error::OlderIndex(_) => ErrorKind::OlderIndex,
            Error::NotKeenWikiLink(_) => ErrorKind::NotKeenWikiLink,
            Error::NotAModPage => ErrorKind::NotAModPage,
            Error::DeadLink(_) => ErrorKind::DeadLink,
            Error::TooLarge(_) => ErrorKind::TooLarge,
            Error::WebPage => ErrorKind::WebPage,
            Error::UnsupportedDownload(_) => ErrorKind::UnsupportedDownload,
            Error::NoSavesFound => ErrorKind::NoSavesFound,
            Error::OtherGame(_) => ErrorKind::OtherGame,
            Error::WorldIncomplete => ErrorKind::WorldIncomplete,
            Error::NotEnoughSpace { .. } => ErrorKind::NotEnoughSpace,
        }
    }
}

/// Error category the frontend can branch on (e.g. to pick a translated message).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    Database,
    Io,
    Internal,
    Archive,
    UnsupportedSource,
    NoGamesFound,
    AlreadyInLibrary,
    Network,
    ChecksumMismatch,
    UnsupportedPlatform,
    RuntimeMissing,
    InvalidRuntime,
    RuntimeTooOld,
    Busy,
    AlreadyRunning,
    ChangingFiles,
    NotFound,
    InvalidLocation,
    InvalidSetting,
    NoModFound,
    IncompatibleInstall,
    MissingGame,
    BadSignature,
    OlderIndex,
    NotKeenWikiLink,
    NotAModPage,
    DeadLink,
    TooLarge,
    WebPage,
    UnsupportedDownload,
    NoSavesFound,
    OtherGame,
    WorldIncomplete,
    NotEnoughSpace,
}

/// The error shape every command returns to the frontend.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub kind: ErrorKind,
    /// Technical message in English, for "details" views; for kinds the
    /// frontend words itself, only the details it fills in.
    pub message: String,
}

impl From<Error> for CommandError {
    fn from(err: Error) -> Self {
        tracing::error!("command failed: {err}");
        CommandError::from_quiet(err)
    }
}

impl CommandError {
    /// For failures that were already logged, e.g. as a warning.
    pub fn from_quiet(err: Error) -> Self {
        CommandError::of(&err)
    }

    /// For an error that is passed on as well.
    pub fn of(err: &Error) -> Self {
        CommandError {
            kind: err.kind(),
            message: err.detail(),
        }
    }
}

pub type CommandResult<T> = std::result::Result<T, CommandError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_error_keeps_kind_and_message() {
        let err = Error::Io(std::io::Error::other("disk on fire"));
        let cmd: CommandError = err.into();
        assert_eq!(cmd.kind, ErrorKind::Io);
        assert_eq!(cmd.message, "I/O error: disk on fire");
    }

    #[test]
    fn worded_kinds_carry_only_their_details() {
        let cmd: CommandError = Error::AlreadyInLibrary("Keen 1 v1.3".into()).into();
        assert_eq!(cmd.kind, ErrorKind::AlreadyInLibrary);
        assert_eq!(cmd.message, "Keen 1 v1.3");
    }

    #[test]
    fn command_error_serializes_camel_case() {
        let cmd = CommandError {
            kind: ErrorKind::Database,
            message: "x".into(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert_eq!(json, r#"{"kind":"database","message":"x"}"#);
    }
}
