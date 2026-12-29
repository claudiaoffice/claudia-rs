//! What the names in an `OpenDocument` text mean to a person (D3283): the one table of what is lost and what is harmless. It is
//! for what `claudia-odf` does not know; what it knows, the mapping asks for field by field.
//!
//! What is in no table is something claudia does not know, and the report says so.

use claudia_odf::{DRAW, LOEXT, MATH, OFFICE, STYLE, SVG, TABLE, TEXT};
use claudia_office::LossEffect::Changed;
use claudia_office::{LossEffect, LossKind};
use claudia_office_package::{Namespace, Unread, UnreadKind, XmlName};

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

/// What a program can say of words for other programs, in the way of web pages.
const XHTML: Namespace = Namespace::new("xhtml", "http://www.w3.org/1999/xhtml");

const ELEMENTS: &[Row] = &[
    Row(MATH, &["math"], Lost(LossKind::Formula, Changed)),
    // What a cell of a table in a text works out.
    Row(TEXT, &["table-formula"], Lost(LossKind::UpdatingField, Changed)),
    Row(
        TEXT,
        &[
            "sequence-decls",
            "variable-decls",
            "user-field-decls",
            "dde-connection-decls",
            "alphabetical-index-auto-mark-file",
        ],
        Harmless(LetGo::ForThePrograms),
    ),
    // What happens at a click, and how a drawing is drawn.
    Row(OFFICE, &["event-listeners"], Harmless(LetGo::ReportedWithTheWhole)),
    Row(
        DRAW,
        &[
            "enhanced-geometry",
            "glue-point",
            "contour-polygon",
            "contour-path",
            "image-map",
        ],
        Harmless(LetGo::ReportedWithTheWhole),
    ),
    Row(SVG, &["title", "desc"], Harmless(LetGo::ReportedWithTheWhole)),
    Row(
        TABLE,
        &[
            "title",
            "desc",
            "table-columns",
            "table-header-columns",
            "table-column-group",
            "table-source",
        ],
        Harmless(LetGo::ReportedWithTheWhole),
    ),
    // Colours to choose from, and the pages that slides are printed on.
    Row(LOEXT, &["theme"], Harmless(LetGo::HowAllLooks)),
    Row(STYLE, &["handout-master"], Harmless(LetGo::HowAllLooks)),
    Row(DRAW, &["layer-set"], Harmless(LetGo::HowAllLooks)),
];

const ATTRIBUTES: &[Row] = &[
    // Of paragraphs, words and lists: the look has been asked for.
    Row(LOEXT, &["marker-style-name"], Harmless(LetGo::AskedForTheLook)),
    Row(
        TEXT,
        &[
            "cond-style-name",
            "class-names",
            "style-override",
            "continue-numbering",
            "continue-list",
            "start-value",
            "restart-numbering",
            "is-list-header",
            "list-id",
            "level",
        ],
        Harmless(LetGo::AskedForTheLook),
    ),
    Row(TEXT, &["id"], Harmless(LetGo::NobodySeesIt)),
    Row(Namespace::XML, &["id"], Harmless(LetGo::NobodySeesIt)),
    Row(
        XHTML,
        &["about", "property", "datatype", "content"],
        Harmless(LetGo::NobodySeesIt),
    ),
    // Of the end of a line beside a picture.
    Row(LOEXT, &["clear"], Harmless(LetGo::ItsWordsAreInTheText)),
    Row(
        TEXT,
        &["use-soft-page-breaks", "global"],
        Harmless(LetGo::ForThePrograms),
    ),
    // Of a kind of page: its name for people, the kind that follows, the drawings behind it.
    Row(
        STYLE,
        &["display-name", "next-style-name"],
        Harmless(LetGo::HowAllLooks),
    ),
    Row(DRAW, &["style-name"], Harmless(LetGo::HowAllLooks)),
];

/// Whole parts by the beginning of their names, which is all of it for those that are no folder.
const PARTS: &[(&[&str], LetGo)] = &[
    (&["meta.xml", "Thumbnails/", "manifest.rdf"], LetGo::AboutTheFile),
    (
        &["settings.xml", "Configurations2/", "layout-cache"],
        LetGo::ForThePrograms,
    ),
    // Lists of macros without any. A macro is known for what it is.
    (&["Basic/", "Dialogs/", "Scripts/"], LetGo::ForThePrograms),
    // Signatures without any, and a list of earlier versions without any.
    (&["META-INF/", "VersionList.xml"], LetGo::ForThePrograms),
    // Fonts for those who don't have them.
    (&["Fonts/"], LetGo::HowAllLooks),
    // What the text shows of these is told of there. One that nothing names is the dot of a list or stands behind the text,
    // which belongs to the look, or it was left behind and nobody sees it.
    (
        &["Pictures/", "media/", "Object", "ObjectReplacements/", "Obj"],
        LetGo::ReportedWithTheWhole,
    ),
];

/// What `unread` means; `None` when no table has it.
pub(super) fn meaning_of(unread: &Unread) -> Option<Meaning> {
    match unread.kind {
        UnreadKind::Element if is_source_of_index(&unread.name) => Some(Harmless(LetGo::ReportedWithTheWhole)),
        UnreadKind::Element => in_table(ELEMENTS, &unread.name),
        // A value that nobody can read may have meant anything.
        UnreadKind::Attribute => in_table(ATTRIBUTES, &unread.name),
        UnreadKind::Part => {
            let name = &unread.name.local;
            let is_it = |begin: &&str| name.starts_with(*begin);
            let found = PARTS.iter().find(|(begins, _)| begins.iter().any(is_it));
            found.map(|(_, why)| Harmless(*why))
        }
        UnreadKind::Value | UnreadKind::Text | UnreadKind::Relationship => None,
    }
}

fn in_table(rows: &[Row], name: &XmlName) -> Option<Meaning> {
    let is_it = |row: &&Row| row.1.iter().any(|local| name.is(&row.0, local));
    rows.iter().find(is_it).map(|row| row.2)
}

/// Whether the element says how an index is made, with the words of its title once more.
fn is_source_of_index(name: &XmlName) -> bool {
    name.is(&TEXT, &name.local) && name.local.ends_with("-source")
}

/// Whether a page or a section says that it has a border or a background. Programs write that there is none, too.
pub(super) fn says_a_border_or_background(unread: &Unread) -> bool {
    let name = unread.name.local.as_str();
    let is_one = matches!(
        name,
        "border" | "border-top" | "border-bottom" | "border-left" | "border-right" | "background-color" | "shadow"
    );
    is_one && !["", "none", "transparent"].contains(&unread.raw.trim())
}
