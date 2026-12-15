//! The crate's error type and `Result`.
use std::path::PathBuf;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{}: {message}", path.display())]
    Parse { path: PathBuf, message: String },
    #[error("cannot serialize {what}: {message}")]
    Serialize { what: &'static str, message: String },
    #[error("invalid id {0:?}: use lowercase letters, digits and single hyphens")]
    InvalidSlug(String),
    #[error("{} is not a Longhand project (no longhand.toml)", .0.display())]
    NotAProject(PathBuf),
    #[error("{} already exists and is not empty", .0.display())]
    AlreadyExists(PathBuf),
    #[error("{0}")]
    Invalid(String),
    /// The file changed on disk since Longhand last read or wrote it, so
    /// saving would overwrite someone else's edits.
    #[error("{} changed on disk since it was opened", .0.display())]
    ChangedOnDisk(PathBuf),
    #[error("version control: {0}")]
    Vcs(String),
    /// An image that can't be read, or can't be converted.
    #[error("{}: {message}", path.display())]
    Image { path: PathBuf, message: String },
}

impl Error {
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io { path: path.into(), source }
    }

    pub(crate) fn parse(path: impl Into<PathBuf>, message: impl ToString) -> Self {
        Self::Parse { path: path.into(), message: message.to_string() }
    }

    pub(crate) fn image(path: impl Into<PathBuf>, message: impl ToString) -> Self {
        Self::Image { path: path.into(), message: message.to_string() }
    }

    pub(crate) fn serialize(what: &'static str, message: impl ToString) -> Self {
        Self::Serialize { what, message: message.to_string() }
    }
}
