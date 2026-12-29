//! Tracked changes. What was deleted stands as ordinary paragraphs in a list before the text, and the text has marks.

use std::collections::BTreeSet;

use claudia_office_package::{Error, OpenElement, XmlChild, XmlReader, xml_type};

use super::block::Block;
use super::paragraph::{Paragraph, PlainText};
use crate::namespaces::{DC, OFFICE, TEXT, XLINK, XML};

xml_type! {
    /// All tracked changes of a text, of a header or of a footer.
    ///
    /// The text beside it is as if all of them were accepted: what was deleted is here and nowhere else, but for what
    /// stands between two marks of a deletion, which [`ShownWords`](crate::ShownWords) leaves out.
    pub struct TrackedChanges {
        /// Whether further changes are tracked.
        attribute is_recording: bool = TEXT "track-changes",
        /// Each change. Their number is the number of changes.
        children regions: ChangedRegion = TEXT "changed-region",
    }
}
xml_type! {
    /// A tracked change: one of the three.
    pub struct ChangedRegion {
        /// Its name, as the marks in the text have it.
        attribute id: String = XML "id",
        /// The same, as older programs look for it.
        attribute old_id: String = TEXT "id",
        /// Something was put in.
        child insertion: OtherChange = TEXT "insertion",
        /// Something was taken out.
        child deletion: Box<Deletion> = TEXT "deletion",
        /// Something looks otherwise.
        child format_change: OtherChange = TEXT "format-change",
    }
}
xml_type! {
    /// Something was put in, or looks otherwise.
    pub struct OtherChange {
        /// Who did it, and when.
        child info: ChangeInfo = OFFICE "change-info",
    }
}
xml_type! {
    /// Something was taken out.
    pub struct Deletion {
        /// Who did it, and when.
        child info: ChangeInfo = OFFICE "change-info",
        /// What was taken out. These are never words of the text.
        ordered deleted: Block,
    }
}
xml_type! {
    /// Who made a change, and when.
    pub struct ChangeInfo {
        /// Who.
        child creator: PlainText = DC "creator",
        /// When, as `2026-12-29T09:00:00`.
        child date: PlainText = DC "date",
        /// What somebody wrote about the change.
        children comments: Paragraph = TEXT "p",
    }
}
xml_type! {
    /// A place in the text that a tracked change is about.
    pub struct ChangeMark {
        /// The name of the change.
        attribute change: String = TEXT "change-id",
    }
}

/// What a part says of deletions that has to be known before its text is read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct DeletionsOfPart {
    /// The deletions whose words stand in the text, between two marks. The standard has marks around insertions only, but
    /// `LibreOffice` takes such words for deleted too. One that begins and never ends is none of them: it would swallow the
    /// rest of the text.
    pub(crate) ranges: BTreeSet<String>,
    /// Where pictures and the like are that were taken out.
    pub(crate) hrefs: BTreeSet<String>,
}

impl DeletionsOfPart {
    /// Goes through the whole part that `xml` reads, and keeps nothing else of it.
    pub(crate) fn find(mut xml: XmlReader<'_>) -> Result<Self, Error> {
        let mut search = Search::default();
        let mut open = vec![xml.root()?];
        while let Some(parent) = open.last() {
            xml.let_go();
            match xml.next_child(parent)? {
                Some(XmlChild::Element(child)) => {
                    search.enter(&child, open.len());
                    open.push(child);
                }
                Some(XmlChild::Text(_)) => {}
                None => {
                    open.pop();
                    search.leave(open.len());
                }
            }
        }
        let ranges = search.deletions.intersection(&search.ended).cloned().collect();
        Ok(Self {
            ranges,
            hrefs: search.hrefs,
        })
    }
}

#[derive(Default)]
struct Search {
    /// The names of the change at hand.
    change: Vec<String>,
    /// How many elements are around the deletion at hand.
    deletion_at: Option<usize>,
    deletions: BTreeSet<String>,
    begun: BTreeSet<String>,
    ended: BTreeSet<String>,
    hrefs: BTreeSet<String>,
}

impl Search {
    fn enter(&mut self, element: &OpenElement, depth: usize) {
        let value = |namespace, local| {
            let mut attributes = element.attributes.iter();
            let attribute = attributes.find(|attribute| attribute.name.is(namespace, local));
            attribute.map(|attribute| attribute.value.clone())
        };
        let name = &element.name;
        if self.deletion_at.is_some() {
            self.hrefs.extend(value(&XLINK, "href"));
        } else if name.is(&TEXT, "changed-region") {
            self.change = value(&XML, "id").into_iter().chain(value(&TEXT, "id")).collect();
        } else if name.is(&TEXT, "deletion") {
            self.deletion_at = Some(depth);
            self.deletions.append(&mut self.change.drain(..).collect());
        } else if name.is(&TEXT, "change-start") {
            self.begun.extend(value(&TEXT, "change-id"));
        } else if name.is(&TEXT, "change-end") {
            let ended = value(&TEXT, "change-id").filter(|id| self.begun.contains(id));
            self.ended.extend(ended);
        }
    }

    fn leave(&mut self, depth: usize) {
        if self.deletion_at == Some(depth) {
            self.deletion_at = None;
        }
    }
}
