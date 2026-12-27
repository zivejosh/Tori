//! Types shared by the whole pipeline.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Kind {
    Document,
    Image,
    Video,
    Audio,
    Archive,
    Installer,
    Code,
    /// Recognised, but none of the above (a font, a calendar file).
    Other,
    /// Not recognised at all.
    Unknown,
}

/// With its article, for use in a sentence.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Document => "a document",
            Kind::Image => "a picture",
            Kind::Video => "a video",
            Kind::Audio => "a sound file",
            Kind::Archive => "an archive",
            Kind::Installer => "an installer",
            Kind::Code => "a code file",
            Kind::Other => "a file of another kind",
            Kind::Unknown => "a file Tori does not recognise",
        })
    }
}

/// A folder the operating system gives every user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Place {
    Desktop,
    Downloads,
    Documents,
    Pictures,
    Videos,
    Music,
}

impl Place {
    pub const ALL: [Place; 6] = [
        Place::Desktop,
        Place::Downloads,
        Place::Documents,
        Place::Pictures,
        Place::Videos,
        Place::Music,
    ];

    /// Its usual English name, for a stand-in folder elsewhere.
    pub(crate) fn folder_name(self) -> &'static str {
        match self {
            Place::Desktop => "Desktop",
            Place::Downloads => "Downloads",
            Place::Documents => "Documents",
            Place::Pictures => "Pictures",
            Place::Videos => "Videos",
            Place::Music => "Music",
        }
    }

    pub fn token(self) -> &'static str {
        match self {
            Place::Desktop => "desktop",
            Place::Downloads => "downloads",
            Place::Documents => "documents",
            Place::Pictures => "pictures",
            Place::Videos => "videos",
            Place::Music => "music",
        }
    }
}

/// A folder the user chose to tidy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    pub path: PathBuf,
    pub place: Option<Place>,
    /// Shown to the user in place of the path.
    pub label: String,
    /// Volume the folder is on. Moves never leave it.
    pub dev: u64,
    /// The cloud-sync folder this is inside, if any. Moves never leave it.
    pub sync_root: Option<PathBuf>,
}

/// Enough to tell that a file is still the one that was scanned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint {
    pub size: u64,
    pub mtime_ns: i64,
    /// The volume's own number for the file.
    pub id: u128,
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    /// The chosen folder it was found in.
    pub root: Arc<Root>,
    pub fp: Fingerprint,
    /// When the file arrived on this disk, where the OS records it.
    pub added_ns: i64,
    pub kind: Kind,
    /// Lower-case, without the dot; empty if none.
    pub ext: String,
    pub taken: Option<Date>,
}

/// A folder with a purpose. Never opened up.
#[derive(Debug, Clone)]
pub struct Unit {
    pub path: PathBuf,
    pub name: String,
    pub root: Arc<Root>,
    /// 1 certain, 2 strong, 3 likely, 4 made by the user.
    pub level: u8,
    pub signal: Signal,
    pub fp: Fingerprint,
    pub contents: Contents,
}

/// What is inside a unit, from names and metadata only.
#[derive(Debug, Clone, Default)]
pub struct Contents {
    pub files: u64,
    pub bytes: u64,
    pub sample: Vec<String>,
    /// The kind nearly all files share, if there is one.
    pub theme: Option<Kind>,
    /// Something inside that would break or be disturbed by a move.
    pub blocker: Option<SkipReason>,
}

/// Why a folder is kept whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Signal {
    UserMark,
    Package,
    Git,
    Venv,
    Cache,
    NoMedia,
    NameMark,
    Customized,
    Project { marker: String },
    AppInstall,
    VirtualMachine,
    Catalog,
    InCatalog,
    Pattern { pattern: String },
    Archive { archive: String },
    SameDownload,
    SavedPage { page: String },
    Unzipped,
    UserFolder,
}

impl fmt::Display for Signal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Signal::UserMark => write!(f, "you asked to keep it together"),
            Signal::Package => write!(f, "your computer treats it as a single document or app"),
            Signal::Git => write!(f, "looks like a coding project (has .git)"),
            Signal::Venv => write!(f, "is a Python environment"),
            Signal::Cache => write!(f, "holds an app's temporary data"),
            Signal::NoMedia => write!(f, "is marked with .nomedia"),
            Signal::NameMark => write!(f, "its name tells other tools to skip it"),
            Signal::Customized => write!(f, "someone set it up with its own icon or tip"),
            Signal::Project { marker } => write!(f, "looks like a project (has {marker})"),
            Signal::AppInstall => write!(f, "looks like an installed app or game"),
            Signal::VirtualMachine => write!(f, "is a virtual machine"),
            Signal::Catalog => write!(f, "has a photo catalog"),
            Signal::InCatalog => write!(f, "a photo catalog points to it"),
            Signal::Pattern { pattern } => write!(f, "has files matching your rule {pattern}"),
            Signal::Archive { archive } => {
                write!(
                    f,
                    "looks unzipped from {archive}, which is right next to it"
                )
            }
            Signal::SameDownload => write!(f, "everything in it came from one download"),
            Signal::SavedPage { page } => write!(f, "belongs to the saved web page {page}"),
            Signal::Unzipped => write!(f, "looks like an unzipped download"),
            Signal::UserFolder => write!(f, "looks like a folder you made"),
        }
    }
}

/// Why a file is going where it is going.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Reason {
    Type {
        kind: Kind,
        ext: String,
    },
    NameContains {
        kind: Kind,
        ext: String,
        word: String,
    },
    Taken {
        year: i16,
        month: i8,
    },
    NoDate,
    Older {
        days: u32,
    },
    Bigger {
        bytes: u64,
    },
    CameFrom {
        place: Place,
    },
    Unit {
        theme: Option<Kind>,
    },
    Chosen,
    CatchAll,
    Undo,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = |kind: &Kind, ext: &str| match ext {
            "" => format!("it is {kind}"),
            _ => format!("it is {kind} ({})", ext.to_uppercase()),
        };
        match self {
            Reason::Type { kind, ext } => write!(f, "{}", what(kind, ext)),
            Reason::NameContains { kind, ext, word } => {
                write!(f, "{} with '{word}' in its name", what(kind, ext))
            }
            Reason::Taken { year, month } => write!(f, "it is a photo from {year}-{month:02}"),
            Reason::NoDate => write!(f, "it is a photo with no date"),
            Reason::Older { days } => write!(f, "it has been there for more than {days} days"),
            Reason::Bigger { bytes } => write!(f, "it is bigger than {} MB", bytes / 1_000_000),
            Reason::CameFrom { place } => write!(f, "it came from {}", place.token()),
            Reason::Unit { theme: Some(_) } => {
                write!(f, "nearly everything in the folder is of this kind")
            }
            Reason::Unit { theme: None } | Reason::Chosen => write!(f, "you chose this place"),
            Reason::CatchAll => write!(f, "no folder in this structure fits it"),
            Reason::Undo => write!(f, "you undid the move"),
        }
    }
}

/// Why something was left where it is.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum SkipReason {
    Hidden,
    Protected,
    UserProtected,
    CloudOnly,
    Downloading,
    JustChanged,
    SavedPage,
    InCatalog,
    RelativeLink,
    OtherDrive,
    UnreadableName,
    NotThisPreset,
    NoMatch,
    NameTaken,
    NeedsChoice,
    PathTooLong,
    BadName,
    NoAccess,
    Special,
    HasProjectInside,
    HasLinksInside,
    TooBigToCheck,
    // Found only when the move is about to happen.
    Changed,
    Missing,
    InUse { app: Option<String> },
    BlockedDestination,
    UnsupportedDrive,
    Failed { message: String },
}

impl SkipReason {
    /// For the log: which reason, with no name or path in it.
    pub(crate) fn code(&self) -> &'static str {
        use SkipReason as S;
        match self {
            S::Changed => "changed",
            S::Missing => "missing",
            S::InUse { .. } => "inUse",
            S::NameTaken => "nameTaken",
            S::NoAccess => "noAccess",
            S::CloudOnly => "cloudOnly",
            S::OtherDrive => "otherDrive",
            S::UnsupportedDrive => "unsupportedDrive",
            S::BlockedDestination => "blockedDestination",
            _ => "other",
        }
    }
}

impl fmt::Display for SkipReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use SkipReason as S;
        let text = match self {
            S::Hidden => "hidden files are left alone",
            S::Protected => "it belongs to the system or an app",
            S::UserProtected => "you asked Tori to leave it alone",
            S::CloudOnly => "it is only in the cloud, not on this computer",
            S::Downloading => "it is still downloading",
            S::JustChanged => "it changed in the last few minutes",
            S::SavedPage => "it is a saved web page and needs the folder next to it",
            S::InCatalog => "a photo catalog points to it",
            S::RelativeLink => "it is a link that would stop working",
            S::OtherDrive => "it is on another drive",
            S::UnreadableName => "its name has characters Tori cannot read",
            S::NoMatch => "nothing in this structure fits it",
            S::NotThisPreset => "this structure does not cover this kind of file",
            S::NameTaken => "a file with that name is already there",
            S::NeedsChoice => "a file with that name is already there; choose what to do",
            S::PathTooLong => "the new location's path would be too long",
            S::BadName => "its name is not allowed in the new location",
            S::NoAccess => "Tori does not have permission",
            S::Special => "it is not an ordinary file",
            S::HasProjectInside => "there is a project or app inside it",
            S::HasLinksInside => "there are links inside it that might stop working",
            S::TooBigToCheck => "there is too much inside it to check",
            S::Changed => "it changed since the preview",
            S::Missing => "it is no longer there",
            S::InUse { app: Some(app) } => return write!(f, "{app} is using it"),
            S::InUse { app: None } => "another app is using it",
            S::BlockedDestination => "something is in the way of the new folder",
            S::UnsupportedDrive => "this drive cannot move files safely",
            S::Failed { message } => return write!(f, "the move failed: {message}"),
        };
        f.write_str(text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skip {
    pub path: PathBuf,
    pub reason: SkipReason,
}

/// Everything the planner needs to know about the disk.
#[derive(Debug, Clone, Default)]
pub struct Scan {
    pub roots: Vec<Arc<Root>>,
    pub files: Vec<FileEntry>,
    pub units: Vec<Unit>,
    pub skips: Vec<Skip>,
    /// Names already present in each folder that was read, in the form
    /// `names::key` gives.
    pub occupied: HashMap<PathBuf, HashSet<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    pub id: u32,
    pub src: PathBuf,
    pub dst: PathBuf,
    /// The scanned folder `dst` is under. It exists; anything below it may not.
    pub base: PathBuf,
    pub is_dir: bool,
    pub fp: Fingerprint,
    /// The drive it is on.
    pub dev: u64,
    pub kind: Kind,
    pub reason: Reason,
    /// Name of the rule that placed it.
    pub rule: String,
    /// Source and destination folders as the user sees them.
    pub from: String,
    pub to: String,
    /// The name got a suffix to avoid a clash.
    pub renamed: bool,
}

#[derive(Debug, Clone)]
pub struct PlannedUnit {
    pub unit: Unit,
    pub label: String,
    /// Where it will go, or why it stays.
    pub outcome: UnitOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum UnitOutcome {
    Moves {
        to: String,
    },
    /// Its level says not to move it.
    Stays,
    AlreadyThere,
    /// No one place matches what is inside.
    Mixed,
    Chosen,
    Blocked {
        reason: SkipReason,
    },
}

/// What the user picked for one folder in the preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum UnitChoice {
    Leave,
    /// A path template such as `{documents}/School`.
    MoveTo {
        to: String,
    },
    /// `confirmed` must be set for level 1 and 2 folders.
    SortFiles {
        #[serde(default)]
        confirmed: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Collision {
    /// Add " (2)" to the name.
    #[default]
    Suffix,
    Skip,
    Ask,
}
