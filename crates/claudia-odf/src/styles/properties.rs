//! What styles say. How something looks comes in with claudia's styles: until then a look is `unread` here, and
//! [`StyleRules`](crate::StyleRules) says whether there is one.

use claudia_office_package::xml_type;

use crate::content::{PlainText, SectionDisplay};
use crate::namespaces::{FO, LOEXT, OFFICE, STYLE, SVG, TEXT, XLINK};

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
        /// The number of the page that begins with it; `auto`, or nothing, if it is one more than that of the page before.
        attribute page_number: String = STYLE "page-number",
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
    /// How pages are. Their borders are `unread`. Lengths are kept as they are written; see
    /// [`length_in_mpt`](claudia_office_package::length_in_mpt).
    pub struct PageLayoutProperties {
        /// `portrait` or `landscape`.
        attribute orientation: String = STYLE "print-orientation",
        /// How wide a page is, as `21cm`.
        attribute width: String = FO "page-width",
        /// How high it is.
        attribute height: String = FO "page-height",
        /// The margin on every side that says nothing of its own.
        attribute margin: String = FO "margin",
        /// From the upper edge to the header, or to the text if there is none.
        attribute margin_top: String = FO "margin-top",
        /// On the right.
        attribute margin_right: String = FO "margin-right",
        /// From the lower edge to the footer, or to the text if there is none.
        attribute margin_bottom: String = FO "margin-bottom",
        /// On the left.
        attribute margin_left: String = FO "margin-left",
        /// The room between a border and what is on the page, on every side that says nothing of its own.
        attribute padding: String = FO "padding",
        /// The same above.
        attribute padding_top: String = FO "padding-top",
        /// On the right.
        attribute padding_right: String = FO "padding-right",
        /// Below.
        attribute padding_bottom: String = FO "padding-bottom",
        /// On the left.
        attribute padding_left: String = FO "padding-left",
        /// Extra room at one side for the binding. `LibreOffice` counts it into the margin on that side, too.
        attribute gutter: String = LOEXT "margin-gutter",
        /// In which digits its pages are counted: `1`, if it does not say, `i` and others.
        attribute number_format: String = STYLE "num-format",
        /// The columns of its text.
        child columns: Columns = STYLE "columns",
        /// A picture behind the text. Programs write that there is none, too.
        child background: BackgroundImage = STYLE "background-image",
    }
}

xml_type! {
    /// The room for a header or a footer.
    pub struct HeaderFooterStyle {
        /// What it says.
        child properties: HeaderFooterProperties = STYLE "header-footer-properties",
    }
}
xml_type! {
    /// How large a header or a footer is. How it looks is `unread`.
    pub struct HeaderFooterProperties {
        /// How high it is.
        attribute height: String = SVG "height",
        /// How high it is at least. `LibreOffice` counts the room between it and the text as a part of it.
        attribute min_height: String = FO "min-height",
        /// The room between a footer and the text above it.
        attribute margin_top: String = FO "margin-top",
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
