//! What the names in a Word file mean to a person (D3252): the one table of what is lost and what is harmless. It is for
//! what `claudia-docx` does not know; what it knows, the mapping asks for field by field.
//!
//! What is in no table is something claudia does not know, and the report says so.

use claudia_docx::W;
use claudia_office::LossEffect::{Changed, Gone};
use claudia_office::{LossEffect, LossKind};
use claudia_office_package::{Namespace, Unread, UnreadKind};
use claudia_ooxml::RelationshipType;
use claudia_ooxml::namespaces::{M, MC};

use crate::let_go::LetGo;

/// What something in a file means to a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Meaning {
    /// A loss.
    Lost(LossKind, LossEffect),
    /// None, for this reason.
    Harmless(LetGo),
}

use Meaning::{Harmless, Lost};

/// Names that mean the same.
struct Row(Namespace, &'static [&'static str], Meaning);

const W14: Namespace = Namespace::new("w14", "http://schemas.microsoft.com/office/word/2010/wordml");
const W16DU: Namespace = Namespace::new("w16du", "http://schemas.microsoft.com/office/word/2023/wordml/word16du");
const WP14: Namespace = Namespace::new(
    "wp14",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing",
);

const ELEMENTS: &[Row] = &[
    Row(M, &["oMath", "oMathPara"], Lost(LossKind::Formula, Changed)),
    Row(W, &["contentPart"], Lost(LossKind::Drawing, Gone)),
    Row(W14, &["contentPart"], Lost(LossKind::Drawing, Gone)),
    // A whole file whose text stands here.
    Row(W, &["subDoc"], Lost(LossKind::EmbeddedFile, Gone)),
    // The number of the page and today's date, as programs before Word 97 had them.
    Row(
        W,
        &[
            "pgNum",
            "dayShort",
            "dayLong",
            "monthShort",
            "monthLong",
            "yearShort",
            "yearLong",
        ],
        Lost(LossKind::UpdatingField, Gone),
    ),
    Row(
        W,
        &["background", "pgBorders", "lnNumType"],
        Lost(LossKind::PageLayout, Changed),
    ),
    Row(W, &["sectPrChange"], Lost(LossKind::TrackedChange, Changed)),
    Row(W, &["sdtEndPr", "rubyPr"], Harmless(LetGo::AskedForTheLook)),
    Row(
        W,
        &[
            "tblPr",
            "tblGrid",
            "tblPrEx",
            "commentRangeStart",
            "commentRangeEnd",
            "annotationRef",
            "moveFromRangeStart",
            "moveFromRangeEnd",
            "moveToRangeStart",
            "moveToRangeEnd",
            "customXmlInsRangeStart",
            "customXmlInsRangeEnd",
            "customXmlDelRangeStart",
            "customXmlDelRangeEnd",
            "customXmlMoveFromRangeStart",
            "customXmlMoveFromRangeEnd",
            "customXmlMoveToRangeStart",
            "customXmlMoveToRangeEnd",
        ],
        Harmless(LetGo::ReportedWithTheWhole),
    ),
    Row(
        W,
        &[
            "bookmarkStart",
            "bookmarkEnd",
            "smartTagPr",
            "customXmlPr",
            "separator",
            "continuationSeparator",
        ],
        Harmless(LetGo::NobodySeesIt),
    ),
    Row(
        W,
        &["proofErr", "lastRenderedPageBreak", "permStart", "permEnd"],
        Harmless(LetGo::ForThePrograms),
    ),
    Row(
        W,
        &[
            "pgMar",
            "docGrid",
            "type",
            "titlePg",
            "vAlign",
            "textDirection",
            "bidi",
            "rtlGutter",
            "pgNumType",
            "footnotePr",
            "endnotePr",
            "noEndnote",
        ],
        Harmless(LetGo::HowAllLooks),
    ),
    Row(
        W,
        &["formProt", "paperSrc", "printerSettings"],
        Harmless(LetGo::ForThePrograms),
    ),
];

const ATTRIBUTES: &[Row] = &[
    Row(
        W,
        &[
            "rsidR",
            "rsidRPr",
            "rsidRDefault",
            "rsidP",
            "rsidDel",
            "rsidTr",
            "rsidSect",
        ],
        Harmless(LetGo::NobodySeesIt),
    ),
    Row(W14, &["paraId", "textId"], Harmless(LetGo::NobodySeesIt)),
    Row(
        MC,
        &["Ignorable", "PreserveAttributes", "ProcessContent", "MustUnderstand"],
        Harmless(LetGo::ForThePrograms),
    ),
    Row(W, &["conformance"], Harmless(LetGo::ForThePrograms)),
    // Of a link, a field, an object and a tracked change.
    Row(
        W,
        &[
            "tgtFrame",
            "tooltip",
            "history",
            "docLocation",
            "dirty",
            "fldLock",
            "dxaOrig",
            "dyaOrig",
        ],
        Harmless(LetGo::ReportedWithTheWhole),
    ),
    Row(WP14, &["anchorId", "editId"], Harmless(LetGo::ReportedWithTheWhole)),
    Row(W14, &["anchorId"], Harmless(LetGo::ReportedWithTheWhole)),
    Row(W16DU, &["dateUtc"], Harmless(LetGo::ReportedWithTheWhole)),
    // Of a tab to a place of the page, of the end of a line beside a picture, and of a tab or a line as Word 95 had them.
    Row(
        W,
        &["alignment", "relativeTo", "leader", "clear"],
        Harmless(LetGo::ItsWordsAreInTheText),
    ),
    // Of words that belong to data of another program.
    Row(W, &["uri", "element"], Harmless(LetGo::NobodySeesIt)),
    // In which direction words are written.
    Row(W, &["val"], Lost(LossKind::TextLook, Changed)),
];

/// Relationships that nothing in the text names, or whose target is in the report by the thing that names it.
const RELATIONSHIPS: &[(&[RelationshipType], Meaning)] = &[
    (
        &[
            RelationshipType::named(
                "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin",
            ),
            RelationshipType::named("http://schemas.microsoft.com/office/2006/relationships/vbaProjectSignature"),
        ],
        Lost(LossKind::DigitalSignature, Gone),
    ),
    (
        &[
            RelationshipType::CORE_PROPERTIES,
            RelationshipType::EXTENDED_PROPERTIES,
            RelationshipType::CUSTOM_PROPERTIES,
            RelationshipType::THUMBNAIL,
            RelationshipType::named("http://schemas.microsoft.com/office/2020/02/relationships/classificationlabels"),
        ],
        Harmless(LetGo::AboutTheFile),
    ),
    (
        &[
            RelationshipType::THEME,
            RelationshipType::office("fontTable"),
            // A list's dots and numbers are the look of the lines that have them.
            RelationshipType::office("numbering"),
            RelationshipType::named("http://schemas.microsoft.com/office/2007/relationships/stylesWithEffects"),
        ],
        Harmless(LetGo::HowAllLooks),
    ),
    (
        &[
            RelationshipType::office("settings"),
            RelationshipType::office("webSettings"),
            RelationshipType::office("printerSettings"),
            RelationshipType::office("attachedTemplate"),
            RelationshipType::office("recipientData"),
            RelationshipType::office("mailMergeSource"),
            RelationshipType::named("http://schemas.microsoft.com/office/2006/relationships/keyMapCustomizations"),
            RelationshipType::named("http://schemas.microsoft.com/office/2006/relationships/attachedToolbars"),
            RelationshipType::named("http://schemas.microsoft.com/office/2011/relationships/webextensiontaskpanes"),
            RelationshipType::named("http://schemas.microsoft.com/office/2006/relationships/ui/extensibility"),
            RelationshipType::named("http://schemas.microsoft.com/office/2007/relationships/ui/extensibility"),
            RelationshipType::named("http://schemas.microsoft.com/office/2006/relationships/ui/userCustomization"),
        ],
        Harmless(LetGo::ForThePrograms),
    ),
    (
        &[
            // Data of other programs. What a text shows of it is in the text.
            RelationshipType::CUSTOM_XML,
            // Pieces of text that Word keeps to put in elsewhere.
            RelationshipType::office("glossaryDocument"),
        ],
        Harmless(LetGo::NobodySeesIt),
    ),
    (
        &[
            // More about comments, and about who wrote them.
            RelationshipType::named("http://schemas.microsoft.com/office/2011/relationships/commentsExtended"),
            RelationshipType::named("http://schemas.microsoft.com/office/2016/09/relationships/commentsIds"),
            RelationshipType::named("http://schemas.microsoft.com/office/2018/08/relationships/commentsExtensible"),
            RelationshipType::named("http://schemas.microsoft.com/office/2011/relationships/people"),
            // What stands in the text names these by their id: a picture, a link, a chart. It is reported there, and what
            // nothing names nobody sees.
            RelationshipType::IMAGE,
            RelationshipType::HYPERLINK,
            RelationshipType::office("chart"),
            RelationshipType::named("http://schemas.microsoft.com/office/2014/relationships/chartEx"),
            RelationshipType::office("chartUserShapes"),
            RelationshipType::office("diagramData"),
            RelationshipType::office("diagramLayout"),
            RelationshipType::office("diagramQuickStyle"),
            RelationshipType::office("diagramColors"),
            RelationshipType::named("http://schemas.microsoft.com/office/2007/relationships/diagramDrawing"),
            RelationshipType::office("oleObject"),
            RelationshipType::office("package"),
            RelationshipType::office("control"),
            RelationshipType::office("aFChunk"),
            RelationshipType::office("subDocument"),
        ],
        Harmless(LetGo::ReportedWithTheWhole),
    ),
];

/// What `unread` means; `None` when no table has it.
pub(super) fn meaning_of(unread: &Unread) -> Option<Meaning> {
    let in_table = |rows: &[Row]| {
        let is_it = |row: &&Row| row.1.iter().any(|name| unread.name.is(&row.0, name));
        rows.iter().find(is_it).map(|row| row.2)
    };
    match unread.kind {
        UnreadKind::Element => in_table(ELEMENTS),
        UnreadKind::Attribute | UnreadKind::Value => in_table(ATTRIBUTES),
        UnreadKind::Relationship => RELATIONSHIPS
            .iter()
            .find(|(types, _)| types.iter().any(|one| one.is_of(unread)))
            .map(|(_, meaning)| *meaning),
        // Nothing in the file leads to it, so no program shows it.
        UnreadKind::Part => Some(Harmless(LetGo::NobodySeesIt)),
        UnreadKind::Text => None,
    }
}
