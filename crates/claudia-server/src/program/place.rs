//! Where this device's author works in a document (D3057; the design skeleton's Q5, agreed by the owner on 2026-12-18,
//! Taiga #1063): their branch, and whether the device is apart. Each user who signs in here
//! has one, in the document's folder as `place-<user>.toml`, never in the document's file (D3206).

use std::collections::BTreeSet;
use std::path::Path;
use std::str::FromStr;

use claudia_core::replication::{AuthorId, Dot};
use serde::{Deserialize, Serialize};

use super::met::AlsoWroteFile;
use super::{DocumentId, DotText, versioned};
use crate::Error;

/// Where this device's author works in a document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuthorPlace {
    /// Where the author's work goes when the device is not apart.
    pub branch: PlaceBranch,
    /// Set while the device is apart (the design skeleton's Q1).
    pub apart: Option<ApartBranch>,
    /// The branches other devices wrote while apart, told at a meeting where both wrote (#1099, the design skeleton's
    /// Q7), in the order told: kept so that the note survives a reload and a restart (the owner, 2026-12-20).
    pub others: Vec<OtherBranch>,
}

/// A branch another device wrote while apart, which main does not have here (#1099).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherBranch {
    /// The branch, by the dot that starts it; main's when the other wrote on main.
    pub branch: Dot,
    /// Its author, by the first of their steps on it that this device lacked at the meeting: their presence names
    /// them once it comes (D3162).
    pub author: Option<AuthorId>,
    /// Its author's name, from their presence, once known; else the window says "another device".
    pub author_name: Option<String>,
    /// Whether it is main, on which this device's author wrote too meanwhile: both texts are together in it (D3218).
    pub together: bool,
}

/// Where the author's work goes when the device is not apart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PlaceBranch {
    /// Main.
    #[default]
    Main,
    /// Main, while the author's offline branch waits to be merged into it: a claim on main touches what the merge
    /// brings in (D3065), and the merge is made again at a release.
    Merging {
        /// The offline branch, by the dot that starts it.
        offline: Dot,
    },
    /// The author's own branch, kept unmerged after both devices wrote while apart (Taiga #1099), until the person is
    /// offered it (Taiga #1066).
    Kept {
        /// The branch, by the dot that starts it.
        branch: Dot,
    },
}

/// Where the author types while the device is apart: their sessions claim nothing there (D3120).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApartBranch {
    /// Apart from main, on the offline branch `From(from)`, named by `started` once its first step is made (D3120).
    FromMain {
        /// Main's heads and the author's own steps pending on main as the device went apart.
        from: BTreeSet<Dot>,
        /// The last step this device had as it went apart, whoever made it: what came after it from another device was
        /// written meanwhile (D3207).
        after: Dot,
        /// The offline branch's first step, once made.
        started: Option<Dot>,
        /// The branch another device wrote on without having seen the last step made here on main, and who, from when it came
        /// until the devices have met: a later connection, or one after a restart, no longer shows it (D3207).
        also_wrote: Option<(Dot, AuthorId)>,
    },
    /// Apart on the kept branch: the author stays on it, and the next meeting decides nothing.
    OnKept,
}

/// What the name of the file of a user's place begins with, in a document's folder; then comes the user's id.
pub(super) const PLACE: &str = "place-";

/// The place file: dots written as D3110 writes them.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceFile {
    /// `"main"`, or the kept branch's dot.
    branch: String,
    /// The offline branch waiting to be merged into main.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    merging: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    apart: Option<ApartFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    others: Vec<OtherFile>,
}

/// The place file's table of another device's branch.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OtherFile {
    branch: String,
    /// 16 hexadecimal digits, as the author file writes an author.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    together: bool,
}

/// The place file's table of where the device is apart.
#[derive(Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "snake_case", deny_unknown_fields)]
enum ApartFile {
    Main {
        from: Vec<String>,
        after: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        started: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        also_wrote: Option<AlsoWroteFile>,
    },
    Kept,
}

/// How the place file writes main.
const MAIN: &str = "main";

impl AuthorPlace {
    /// Whether what the author wrote is on main, or about to be merged into it.
    pub(crate) fn is_on_main(&self) -> bool {
        matches!(self.branch, PlaceBranch::Main | PlaceBranch::Merging { .. })
    }

    /// The place as the file at `path` keeps it; the default when there is none.
    pub(super) fn read(path: &Path) -> Result<Self, Error> {
        let Some(file) = versioned::read::<PlaceFile>(path)? else {
            return Ok(Self::default());
        };
        let dot = |text: &str| -> Result<Dot, Error> {
            DocumentId::from_str(text)
                .map(DocumentId::creating_step)
                .map_err(|_| versioned::corrupt(path, format!("not a dot: {text:?}")))
        };
        let branch = match (file.branch.as_str(), file.merging) {
            (MAIN, None) => PlaceBranch::Main,
            (MAIN, Some(offline)) => PlaceBranch::Merging {
                offline: dot(&offline)?,
            },
            (_, Some(_)) => return Err(versioned::corrupt(path, "a kept branch merging".to_owned())),
            (branch, None) => PlaceBranch::Kept { branch: dot(branch)? },
        };
        let apart = match file.apart {
            None => None,
            Some(ApartFile::Kept) => Some(ApartBranch::OnKept),
            Some(ApartFile::Main {
                from,
                after,
                started,
                also_wrote,
            }) => Some(ApartBranch::FromMain {
                from: from.iter().map(|text| dot(text)).collect::<Result<_, _>>()?,
                after: dot(&after)?,
                started: started.as_deref().map(dot).transpose()?,
                also_wrote: also_wrote.map(|wrote| wrote.read(path)).transpose()?,
            }),
        };
        let others = file
            .others
            .iter()
            .map(|other| {
                Ok(OtherBranch {
                    branch: dot(&other.branch)?,
                    author: other
                        .author
                        .as_deref()
                        .map(|digits| versioned::hex(path, digits).map(AuthorId))
                        .transpose()?,
                    author_name: other.name.clone(),
                    together: other.together,
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Self { branch, apart, others })
    }

    /// Writes the place to `path`, atomically.
    pub(super) fn write(&self, path: &Path) -> Result<(), Error> {
        let text = |dot: &Dot| DotText(*dot).to_string();
        let (branch, merging) = match &self.branch {
            PlaceBranch::Main => (MAIN.to_owned(), None),
            PlaceBranch::Merging { offline } => (MAIN.to_owned(), Some(text(offline))),
            PlaceBranch::Kept { branch } => (text(branch), None),
        };
        let apart = self.apart.as_ref().map(|apart| match apart {
            ApartBranch::FromMain {
                from,
                after,
                started,
                also_wrote,
            } => ApartFile::Main {
                from: from.iter().map(text).collect(),
                after: text(after),
                started: started.as_ref().map(text),
                also_wrote: also_wrote.map(AlsoWroteFile::of),
            },
            ApartBranch::OnKept => ApartFile::Kept,
        });
        let file = PlaceFile {
            branch,
            merging,
            apart,
            others: self
                .others
                .iter()
                .map(|other| OtherFile {
                    branch: text(&other.branch),
                    author: other.author.map(|author| versioned::hex_of(author.0.to_be_bytes())),
                    name: other.author_name.clone(),
                    together: other.together,
                })
                .collect(),
        };
        versioned::write(path, &file)
    }
}
