//! Paragraphs and what stands in their lines.

use claudia_office_package::{Namespace, xml_choice, xml_type};
use claudia_ooxml::namespaces::{MC, R};
use claudia_ooxml::{AlternateContent, AlternateItem};

use crate::namespaces::{UNDERSTOOD, W};
use crate::properties::{NamedValue, ParagraphProperties, Toggle};
use crate::run::Run;

xml_type! {
    /// A paragraph.
    pub struct Paragraph {
        /// Its properties.
        child properties: Box<ParagraphProperties> = W "pPr",
        /// Its runs and what stands among them, in order.
        ordered items: ParagraphItem,
    }
}
xml_choice! {
    /// What stands in the lines of a paragraph.
    pub enum ParagraphItem {
        /// Words with one look.
        element Run(Run) = W "r",
        /// A link.
        element Link(Link) = W "hyperlink",
        /// A field whose code and result are in one element.
        element SimpleField(SimpleField) = W "fldSimple",
        /// A content control around a part of a paragraph.
        element ContentControl(InlineContentControl) = W "sdt",
        /// Something that a tracked change put in.
        element Inserted(TrackedItems) = W "ins",
        /// Something that a tracked change took out.
        element Deleted(TrackedItems) = W "del",
        /// Something that was moved away from here.
        element MovedFrom(TrackedItems) = W "moveFrom",
        /// Something that was moved to here.
        element MovedTo(TrackedItems) = W "moveTo",
        /// Words that a program recognised as a name, a date or the like.
        element SmartTag(MarkedItems) = W "smartTag",
        /// Words that belong to data of another program.
        element CustomXml(MarkedItems) = W "customXml",
        /// Words in a writing direction of their own.
        element Direction(MarkedItems) = W "dir",
        /// Words whose characters are forced into a direction.
        element ForcedDirection(MarkedItems) = W "bdo",
        /// The same in several forms, of which one counts.
        element Alternate(AlternateContent<ParagraphItem>) = MC "AlternateContent",
    }
}

impl AlternateItem for ParagraphItem {
    const UNDERSTOOD: &'static [Namespace] = UNDERSTOOD;
}

xml_type! {
    /// A link.
    pub struct Link {
        /// The relationship to where it leads, when that is outside this text. See
        /// [`WordFile::follow_id`](crate::WordFile::follow_id).
        attribute relationship: String = R "id",
        /// The bookmark it leads to, in this text or in the other one.
        attribute bookmark: String = W "anchor",
        /// Its words.
        ordered items: ParagraphItem,
    }
}
xml_type! {
    /// A field whose code and result are in one element.
    pub struct SimpleField {
        /// Its code. Never words.
        attribute code: String = W "instr",
        /// Its result.
        ordered items: ParagraphItem,
    }
}
xml_type! {
    /// What a tracked change is about.
    pub struct TrackedItems {
        /// Its number among the changes.
        attribute id: String = W "id",
        /// Who made it.
        attribute author: String = W "author",
        /// When, as `2026-12-27T09:00:00Z`.
        attribute date: String = W "date",
        /// What was put in or taken out.
        ordered items: ParagraphItem,
    }
}
xml_type! {
    /// Something around words that says more about them. What it says is `unread`.
    pub struct MarkedItems {
        /// The words.
        ordered items: ParagraphItem,
    }
}
xml_type! {
    /// A content control around a part of a paragraph.
    pub struct InlineContentControl {
        /// What it is.
        child properties: ContentControlProperties = W "sdtPr",
        /// What is in it.
        child content: MarkedItems = W "sdtContent",
    }
}
xml_type! {
    /// What a content control is. Which kind of thing can be filled in is `unread`.
    pub struct ContentControlProperties {
        /// Its title.
        child title: NamedValue = W "alias",
        /// Whether what is in it only asks a person to fill it in.
        child is_placeholder: Toggle = W "showingPlcHdr",
    }
}
