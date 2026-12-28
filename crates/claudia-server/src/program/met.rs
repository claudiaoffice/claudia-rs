//! What this device knows of the document meeting other devices (D3181, D3206): whoever signs in here, it is the same, and it
//! is kept also while nobody has signed in.

use std::path::Path;

use claudia_core::replication::{AuthorId, Dot};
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
    /// Those claims, when the first meeting came while the document was locked: whoever signs in next lets them go.
    pub to_let_go: Vec<Dot>,
    /// The branch somebody wrote on in a copy of the file, and who, when the first meeting that showed it came while the
    /// document was locked (D3226): whoever signs in next is told.
    pub also_wrote: Option<(Dot, AuthorId)>,
    /// The last step this device had as the last place that has the document was removed (D3218), until the document meets
    /// another device again: what came after it from others was written meanwhile (D3207).
    pub alone_after: Option<Dot>,
    /// Who else wrote on main while no place was left that has the document, when the author here did too (D3218): whoever signs
    /// in next is told that both texts are together.
    pub came_together: Option<AuthorId>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    also_wrote: Option<AlsoWroteFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    alone_after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    came_together: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AlsoWroteFile {
    branch: String,
    author: String,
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
            also_wrote: file
                .also_wrote
                .map(|wrote| Ok::<_, Error>((dot(&wrote.branch)?, AuthorId(versioned::hex(&path, &wrote.author)?))))
                .transpose()?,
            alone_after: file.alone_after.as_deref().map(dot).transpose()?,
            came_together: file
                .came_together
                .map(|author| versioned::hex(&path, &author).map(AuthorId))
                .transpose()?,
        })
    }

    /// Keeps it in the document's folder `folder`, on the disk before it returns.
    pub(super) fn write(&self, folder: &Path) -> Result<(), Error> {
        let file = MetFile {
            has_met: self.has_met,
            came_as_a_file: self.came_as_a_file,
            to_let_go: self.to_let_go.iter().map(|dot| DotText(*dot).to_string()).collect(),
            also_wrote: self.also_wrote.map(|(branch, author)| AlsoWroteFile {
                branch: DotText(branch).to_string(),
                author: versioned::hex_of(author.0.to_be_bytes()),
            }),
            alone_after: self.alone_after.map(|dot| DotText(dot).to_string()),
            came_together: self
                .came_together
                .map(|author| versioned::hex_of(author.0.to_be_bytes())),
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
            also_wrote: Some((dot(2), AuthorId(0xcd))),
            alone_after: Some(dot(7)),
            came_together: Some(AuthorId(0xef)),
        };
        met.write(&folder).unwrap();
        let again = Met::read(&folder).unwrap();
        std::fs::write(folder.join(MET), "format = 1\nhas_met = true\nto_let_go = [\"x\"]\n").unwrap();
        let no_dot = Met::read(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(nobody, Met::default());
        assert_eq!(again, met);
        assert!(matches!(no_dot, Err(Error::Corrupt { .. })));
    }
}
