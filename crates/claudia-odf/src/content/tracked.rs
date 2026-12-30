//! Tracked changes. What was deleted stands as ordinary paragraphs in a list before the text, and the text has marks.

use std::collections::{BTreeSet, HashMap, HashSet};

use claudia_office_package::{
    Error, FilePosition, OpenElement, Unread, XmlChild, XmlName, XmlReader, XmlType, XmlWriter, xml_type,
};

use super::block::Block;
use super::paragraph::{Paragraph, PlainText};
use crate::namespaces::{DC, LOEXT, OFFICE, TABLE, TEXT, XLINK, XML};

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
    /// A tracked change: one of the three, or several, if somebody took out what somebody else had put in.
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
    /// What the file has of a [`ChangeMark`].
    struct WrittenMark {
        /// The name of the change.
        attribute change: String = TEXT "change-id",
    }
}

/// A place in the text that a tracked change is about.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChangeMark {
    /// The name of the change.
    pub change: Option<String>,
    /// What the file has here that no other field holds.
    pub unread: Vec<Unread>,
    /// Where it stands, for a mark that was read. The name alone does not say which of several marks it is.
    position: Option<FilePosition>,
}

impl XmlType for ChangeMark {
    fn read(element: OpenElement, xml: &mut XmlReader<'_>) -> Result<Self, Error> {
        let position = Some(xml.position());
        let WrittenMark { change, unread } = WrittenMark::read(element, xml)?;
        Ok(Self {
            change,
            unread,
            position,
        })
    }

    fn write_content(&self, xml: &mut XmlWriter<'_>) -> Result<(), Error> {
        let written = WrittenMark {
            change: self.change.clone(),
            unread: self.unread.clone(),
        };
        written.write_content(xml)
    }
}

impl ChangeMark {
    /// Whether a deletion begins here whose words stand in the text up to its other mark.
    pub(super) fn begins_one_of(&self, ranges: &DeletedRanges) -> bool {
        self.position.as_ref().is_some_and(|position| ranges.contains(position))
    }
}

/// Where deletions begin whose words stand in the text, up to a second mark. The standard has marks around insertions only,
/// but `LibreOffice` takes such words for deleted too.
///
/// Only one whose end is reached in the same text is here: another would take all that follows for deleted.
pub(crate) type DeletedRanges = HashSet<FilePosition>;

/// What a part says of deletions that has to be known before its text is read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct DeletionsOfPart {
    pub(crate) ranges: DeletedRanges,
    /// Where pictures and the like are that were taken out.
    pub(crate) hrefs: BTreeSet<String>,
}

impl DeletionsOfPart {
    /// Goes through the whole part that `xml` reads, and keeps nothing else of it.
    pub(crate) fn find(mut xml: XmlReader<'_>) -> Result<Self, Error> {
        let mut search = Search::default();
        let root = xml.root()?;
        search.texts.push(OpenRanges::default());
        let mut open = vec![(root, true)];
        while let Some((parent, is_text_of_its_own)) = open.last() {
            xml.let_go();
            match xml.next_child(parent)? {
                Some(XmlChild::Element(child)) => {
                    search.enter(&child, &mut xml, open.len());
                    let is_text_of_its_own = !belongs_to_the_text(&child.name);
                    if is_text_of_its_own {
                        search.texts.push(OpenRanges::default());
                    }
                    open.push((child, is_text_of_its_own));
                }
                Some(XmlChild::Text(_)) => {}
                None => {
                    if *is_text_of_its_own {
                        search.texts.pop();
                    }
                    open.pop();
                    search.leave(open.len());
                }
            }
        }
        let Search {
            deletions,
            whole,
            hrefs,
            ..
        } = search;
        let of_deletions = whole.into_iter().filter(|(id, _)| deletions.contains(id));
        Ok(Self {
            ranges: of_deletions.map(|(_, begin)| begin).collect(),
            hrefs,
        })
    }
}

/// Whether what stands in this element is read as a part of the text around it, in its order. What stands in any other is a
/// text of its own, such as a note or a box, or is no text, such as a field: a mark in there is not reached from here.
fn belongs_to_the_text(name: &XmlName) -> bool {
    let of_text = [
        "p",
        "h",
        "span",
        "a",
        "meta",
        "meta-field",
        "ruby",
        "ruby-base",
        "list",
        "list-item",
        "list-header",
        "numbered-paragraph",
        "section",
        "table-of-content",
        "illustration-index",
        "table-index",
        "object-index",
        "user-index",
        "alphabetical-index",
        "bibliography",
        "index-body",
        "index-title",
    ];
    let of_tables = [
        "table",
        "table-header-rows",
        "table-rows",
        "table-row-group",
        "table-row",
        "table-cell",
    ];
    let local = name.local.as_str();
    (name.is(&TEXT, local) && of_text.contains(&local))
        || (name.is(&TABLE, local) && of_tables.contains(&local))
        || name.is(&LOEXT, "content-control")
}

/// Where in one text a stretch began for each change that did not end so far.
type OpenRanges = HashMap<String, FilePosition>;

#[derive(Default)]
struct Search {
    /// The names of the change at hand.
    change: Vec<String>,
    /// How many elements are around the deletion at hand.
    deletion_at: Option<usize>,
    deletions: BTreeSet<String>,
    /// The texts around the place at hand, the innermost last.
    texts: Vec<OpenRanges>,
    /// The stretches that ended in the text they began in: of which change, and where they began.
    whole: Vec<(String, FilePosition)>,
    hrefs: BTreeSet<String>,
}

impl Search {
    fn enter(&mut self, element: &OpenElement, xml: &mut XmlReader<'_>, depth: usize) {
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
        } else if let Some(text) = self.texts.last_mut()
            && let Some(id) = value(&TEXT, "change-id")
        {
            if name.is(&TEXT, "change-start") {
                text.entry(id).or_insert_with(|| xml.position());
            } else if name.is(&TEXT, "change-end") {
                let begin = text.remove(&id);
                self.whole.extend(begin.map(|begin| (id, begin)));
            }
        }
    }

    fn leave(&mut self, depth: usize) {
        if self.deletion_at == Some(depth) {
            self.deletion_at = None;
        }
    }
}
