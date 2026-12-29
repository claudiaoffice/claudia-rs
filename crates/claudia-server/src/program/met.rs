//! What this device knows of the document meeting other devices (D3181, D3206): whoever signs in here, it is the same, and it
//! is kept also while nobody has signed in.

use std::path::Path;

use claudia_core::replication::{AuthorId, Dot, VersionVector};
use serde::{Deserialize, Serialize};

use super::{DocumentId, DotText, versioned};
use crate::Error;

/// The file of it, in a document's folder.
pub(super) const MET: &str = "met.toml";

/// Whether the document met another device here, and what is left to do about it once somebody signs in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Met {
    /// Whether a connection of this document ever caught up here, or it came as a first replica (Q1): a document that
    /// met no other device cannot be on one, so it never counts itself apart.
    pub has_met: bool,
    /// Whether the document's file came from elsewhere, or went back in time, and the document has met no other device
    /// since: it may hold claims of people who type in them no more, or elsewhere, which are let go at the first meeting
    /// (D3228).
    pub came_as_a_file: bool,
    /// Those claims, until who is signed in lets them go.
    pub to_let_go: Vec<Dot>,
    /// How far the claims go that are to be let go, when that was found while the document was locked (D3267): which of them nobody
    /// released is known once somebody signs in.
    pub let_go_up_to: VersionVector,
    /// The branch somebody wrote on in a copy of the file, and who (D3226), from when it came until who is signed in is told,
    /// as a connection is caught up or as they sign in.
    pub also_wrote: Option<(Dot, AuthorId)>,
    /// Whether the last place that has the document was removed (D3218), until the document meets another device again.
    pub alone: bool,
    /// How many steps were kept as the document met another device again after that, when it was locked then (D3267): whether what
    /// somebody wrote was on main by then is known once somebody signs in.
    pub together_once: Option<usize>,
    /// Who else wrote on main meanwhile, when the author here did too (D3218), from when it came until who is signed in is told
    /// that both texts are together.
    pub came_together: Option<AuthorId>,
    /// The meetings that brought a step before what it follows, or while the document was locked, which is judged once it is
    /// delivered (D3266, D3267).
    pub unjudged: Vec<UnjudgedMeeting>,
}

/// How a meeting with another device began that brought a step which waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnjudgedMeeting {
    /// How many steps were kept here, as they stand in the document's file.
    pub kept_before: usize,
    /// How many were as this was kept, before the first step to be judged by it: those before were judged as they came.
    pub kept_since: usize,
    /// Whether the document had met no other device before.
    pub first: bool,
    /// Whether the last place that has the document had been removed (D3218).
    pub alone: bool,
    /// Whether a crash had left typing unfinished that the first have says nothing of.
    pub typed_unseen: bool,
    /// The steps the other device had.
    pub theirs: VersionVector,
}

/// The file, its dots as D3110 writes them.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MetFile {
    has_met: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    came_as_a_file: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    to_let_go: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    let_go_up_to: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    also_wrote: Option<AlsoWroteFile>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    alone: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    together_once: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    came_together: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unjudged: Vec<UnjudgedMeetingFile>,
}

/// A meeting still to be judged, the last step of each opening the other device had as a dot.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnjudgedMeetingFile {
    kept_before: usize,
    #[serde(default)]
    kept_since: usize,
    first: bool,
    alone: bool,
    typed_unseen: bool,
    theirs: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AlsoWroteFile {
    branch: String,
    author: String,
}

impl AlsoWroteFile {
    /// `branch`, which `author` wrote on, as a file of the document's folder keeps it.
    pub(super) fn of((branch, author): (Dot, AuthorId)) -> Self {
        Self {
            branch: DotText(branch).to_string(),
            author: versioned::hex_of(author.0.to_be_bytes()),
        }
    }

    /// The branch and who wrote on it, as the file at `path` keeps them.
    pub(super) fn read(&self, path: &Path) -> Result<(Dot, AuthorId), Error> {
        let branch = self.branch.parse().map(DocumentId::creating_step);
        let branch = branch.map_err(|_| versioned::corrupt(path, format!("not a dot: {:?}", self.branch)))?;
        Ok((branch, AuthorId(versioned::hex(path, &self.author)?)))
    }
}

impl Met {
    /// What the document's folder `folder` keeps; that it met nobody, when it keeps nothing.
    pub(super) fn read(folder: &Path) -> Result<Self, Error> {
        let path = folder.join(MET);
        let Some(file) = versioned::read::<MetFile>(&path)? else {
            return Ok(Self::default());
        };
        let dot = |text: &str| {
            let read = text.parse().map(DocumentId::creating_step);
            read.map_err(|_| versioned::corrupt(&path, format!("not a dot: {text:?}")))
        };
        Ok(Self {
            has_met: file.has_met,
            came_as_a_file: file.came_as_a_file,
            to_let_go: file.to_let_go.iter().map(|text| dot(text)).collect::<Result<_, _>>()?,
            let_go_up_to: (file.let_go_up_to.iter())
                .map(|text| dot(text))
                .collect::<Result<_, _>>()?,
            also_wrote: file.also_wrote.map(|wrote| wrote.read(&path)).transpose()?,
            alone: file.alone,
            together_once: file.together_once,
            came_together: file
                .came_together
                .map(|author| versioned::hex(&path, &author).map(AuthorId))
                .transpose()?,
            unjudged: (file.unjudged.iter())
                .map(|meeting| {
                    Ok(UnjudgedMeeting {
                        kept_before: meeting.kept_before,
                        kept_since: meeting.kept_since,
                        first: meeting.first,
                        alone: meeting.alone,
                        typed_unseen: meeting.typed_unseen,
                        theirs: meeting.theirs.iter().map(|text| dot(text)).collect::<Result<_, _>>()?,
                    })
                })
                .collect::<Result<_, Error>>()?,
        })
    }

    /// Keeps it in the document's folder `folder`, on the disk before it returns.
    pub(super) fn write(&self, folder: &Path) -> Result<(), Error> {
        let file = MetFile {
            has_met: self.has_met,
            came_as_a_file: self.came_as_a_file,
            to_let_go: self.to_let_go.iter().map(|dot| DotText(*dot).to_string()).collect(),
            let_go_up_to: self.let_go_up_to.lasts().map(|dot| DotText(dot).to_string()).collect(),
            also_wrote: self.also_wrote.map(AlsoWroteFile::of),
            alone: self.alone,
            together_once: self.together_once,
            came_together: self
                .came_together
                .map(|author| versioned::hex_of(author.0.to_be_bytes())),
            unjudged: (self.unjudged.iter())
                .map(|meeting| UnjudgedMeetingFile {
                    kept_before: meeting.kept_before,
                    kept_since: meeting.kept_since,
                    first: meeting.first,
                    alone: meeting.alone,
                    typed_unseen: meeting.typed_unseen,
                    theirs: meeting.theirs.lasts().map(|dot| DotText(dot).to_string()).collect(),
                })
                .collect(),
        };
        versioned::write(&folder.join(MET), &file)
    }
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::OpeningId;

    use super::*;

    #[test]
    fn what_was_met_reads_back_as_it_was_kept() {
        let folder = std::env::temp_dir().join(format!("claudia-server-met-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let dot = |counter| Dot {
            opening: OpeningId::from_random(0xab),
            counter,
        };
        let nobody = Met::read(&folder).unwrap();
        let met = Met {
            has_met: true,
            came_as_a_file: true,
            to_let_go: vec![dot(1), dot(0x1f)],
            let_go_up_to: [dot(6)].into_iter().collect(),
            also_wrote: Some((dot(2), AuthorId(0xcd))),
            alone: true,
            together_once: Some(9),
            came_together: Some(AuthorId(0xef)),
            unjudged: vec![UnjudgedMeeting {
                kept_before: 3,
                kept_since: 5,
                first: true,
                alone: false,
                typed_unseen: true,
                theirs: [dot(4)].into_iter().collect(),
            }],
        };
        met.write(&folder).unwrap();
        let again = Met::read(&folder).unwrap();
        std::fs::write(folder.join(MET), "format = 1\nhas_met = true\nto_let_go = [\"x\"]\n").unwrap();
        let no_dot = Met::read(&folder);
        for wrong in [
            "let_go_up_to = [\"x\"]",
            "came_together = \"Ana\"",
            "[[unjudged]]\nkept_before = 1\nfirst = true\nalone = false\ntyped_unseen = false\ntheirs = [\"x\"]",
        ] {
            std::fs::write(folder.join(MET), format!("format = 1\nhas_met = true\n{wrong}\n")).unwrap();
            assert!(matches!(Met::read(&folder), Err(Error::Corrupt { .. })), "{wrong}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(nobody, Met::default());
        assert_eq!(again, met);
        assert!(matches!(no_dot, Err(Error::Corrupt { .. })));
    }
}
