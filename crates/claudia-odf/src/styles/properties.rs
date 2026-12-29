//! What styles say. How something looks comes in with claudia's styles: until then a look is `unread` here, and
//! [`StyleRules`](crate::StyleRules) says whether there is one.

use claudia_office_package::xml_type;

use crate::content::{PlainText, SectionDisplay};
use crate::namespaces::{FO, OFFICE, STYLE, TEXT, XLINK};

xml_type! {
    /// What a style says of words. Everything in `unread` is how they look, but for their language and the numbers of
    /// revisions.
    pub struct TextProperties {
        /// Whether they are shown.
        attribute display: SectionDisplay = TEXT "display",
    }
}
xml_type! {
    /// What a style says of paragraphs. Everything in `unread` is how they look.
    pub struct ParagraphProperties {
        /// What ends before the paragraph: `page`, `column`, or nothing (`auto`).
        attribute break_before: String = FO "break-before",
        /// What ends after it.
        attribute break_after: String = FO "break-after",
    }
}
xml_type! {
    /// What a style says of tables. How they look is `unread`.
    pub struct TableProperties {
        /// What ends before the table: `page`, `column`, or nothing (`auto`).
        attribute break_before: String = FO "break-before",
        /// What ends after it.
        attribute break_after: String = FO "break-after",
    }
}
xml_type! {
    /// What a style says of sections.
    pub struct SectionProperties {
        /// The columns of its text.
        child columns: Columns = STYLE "columns",
        /// A picture behind the text. Programs write that there is none, too.
        child background: BackgroundImage = STYLE "background-image",
    }
}
xml_type! {
    /// A picture behind a page or a section.
    pub struct BackgroundImage {
        /// Where it is: a part of the file, or an address outside. Nothing is ever fetched.
        attribute href: String = XLINK "href",
        /// The picture itself, when it stands right here.
        child data: PlainText = OFFICE "binary-data",
    }
}
xml_type! {
    /// The columns of a text.
    pub struct Columns {
        /// How many; one, if it does not say.
        attribute count: u32 = FO "column-count",
    }
}
xml_type! {
    /// How pages are. Their margins and borders are `unread`.
    pub struct PageLayoutProperties {
        /// `portrait` or `landscape`.
        attribute orientation: String = STYLE "print-orientation",
        /// How wide a page is, as `21cm`.
        attribute width: String = FO "page-width",
        /// How high it is.
        attribute height: String = FO "page-height",
        /// The columns of its text.
        child columns: Columns = STYLE "columns",
        /// A picture behind the text. Programs write that there is none, too.
        child background: BackgroundImage = STYLE "background-image",
    }
}

impl BackgroundImage {
    /// Whether there is one.
    #[must_use]
    pub fn is_there(&self) -> bool {
        self.href.as_ref().is_some_and(|href| !href.is_empty()) || self.data.is_some()
    }
}

impl Columns {
    /// Whether there is more than one.
    #[must_use]
    pub fn are_several(&self) -> bool {
        self.count.is_some_and(|count| count > 1)
    }
}
