use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// Why a whole request could not be carried out. A single file that cannot
/// move is a [`crate::SkipReason`] instead.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("Tori is already running")]
    Busy,
    #[error("Tori's history was made by a newer version of Tori")]
    NewerHistory,
    /// Never replaced by defaults: that would forget what must not be touched.
    #[error("Tori cannot read its saved {what}")]
    Damaged {
        what: &'static str,
        #[source]
        source: serde_json::Error,
    },
    #[error("could not use Tori's own history: {0}")]
    Journal(#[from] rusqlite::Error),
    #[error("could not {op} {}: {source}", path.display())]
    Io {
        op: Op,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

/// What was being done when the disk said no.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Op {
    Look,
    Find,
    Create,
    Lock,
    Write,
    Move,
    Save,
}

impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Op::Look => "look at",
            Op::Find => "find",
            Op::Create => "create",
            Op::Lock => "lock",
            Op::Write => "write",
            Op::Move => "move",
            Op::Save => "make sure of the changes in",
        })
    }
}

impl Error {
    /// A short code for the UI and the log. Holds no path.
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Invalid(_) => "invalid",
            Error::Busy => "busy",
            Error::NewerHistory => "newerHistory",
            Error::Damaged { .. } => "damaged",
            Error::Journal(_) => "journal",
            Error::Io { .. } => "io",
        }
    }
}

/// Attach what was being done, and to what, to an I/O error.
pub(crate) trait At<T> {
    fn at(self, op: Op, path: &Path) -> Result<T>;
}

impl<T> At<T> for io::Result<T> {
    fn at(self, op: Op, path: &Path) -> Result<T> {
        self.map_err(|source| Error::Io {
            op,
            path: path.into(),
            source,
        })
    }
}

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(message.into()))
}
