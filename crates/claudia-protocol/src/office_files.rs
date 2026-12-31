//! What importing and exporting a file of another program share: which formats there are, and what a file or a document could
//! not hold (D3242).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The formats of other programs' files that are imported and exported, by the codes documents keep (D3247).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum FileFormat {
    /// Word.
    Docx,
    /// An `OpenDocument` text.
    Odt,
}

/// A line of the report on what an import or an export loses (D3242).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Loss {
    /// What it is about.
    pub kind: LossKind,
    /// Whether it is gone or changed.
    pub effect: LossEffect,
    /// How many there were.
    pub count: u32,
    /// Which ones, as the file or the document calls them, such as a form field's title: at most three. Their words, not claudia's.
    pub details: Vec<String>,
}

/// What an import or an export can lose, by the codes documents keep (D3247, D3252). The window has the words, for each way
/// its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LossKind {
    /// Remarks beside the text.
    Comment,
    /// What stands at the top and bottom of every page.
    HeaderOrFooter,
    /// A program in the file.
    Macro,
    /// A picture.
    Picture,
    /// Lines, arrows and shapes.
    Drawing,
    /// A chart.
    Chart,
    /// Another file inside this one.
    EmbeddedFile,
    /// The signature of who vouched for the file.
    DigitalSignature,
    /// What the text was before, kept inside the file.
    EarlierVersion,
    /// Bold words, headings, lists: how the text looks. Its count says nothing.
    TextLook,
    /// Columns, page breaks, borders. Its count says nothing.
    PageLayout,
    /// Pages of several kinds, of which a document has one. Its count says nothing.
    VariousPages,
    /// A page that no document can have, so that it gets another. Its count says nothing.
    UnusablePage,
    /// The numbers of the pages, which look different then. Its count says nothing.
    PageNumber,
    /// A change that somebody proposed.
    TrackedChange,
    /// A table.
    Table,
    /// A field to fill in.
    FormField,
    /// A box with a text of its own.
    TextBox,
    /// Where words lead.
    Link,
    /// Words that a program keeps up to date, such as a table of contents.
    UpdatingField,
    /// A formula.
    Formula,
    /// A sign that only its font shows.
    Symbol,
    /// Words nobody saw in the file.
    HiddenText,
    /// A footnote or an endnote.
    Footnote,
    /// Something claudia has no name for.
    SomethingUnknown,
}

/// What became of what an import or an export lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LossEffect {
    /// It will not be in the document, or in the file.
    Gone,
    /// It will be there in another form.
    Changed,
}
