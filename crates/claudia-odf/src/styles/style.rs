//! The part with the styles: named styles, automatic ones, and pages with their headers and footers.

use claudia_office_package::{xml_choice, xml_type, xml_value};

use super::font::FontFaces;
use super::properties::{
    HeaderFooterStyle, PageLayoutProperties, ParagraphProperties, SectionProperties, TableProperties, TextProperties,
};
use super::rules::StyleRules;
use crate::content::Block;
use crate::namespaces::{LOEXT, OFFICE, STYLE, TEXT};

xml_type! {
    /// The part with the styles of a file.
    pub struct DocumentStyles {
        /// The version of the format.
        attribute version: String = OFFICE "version",
        /// The fonts that the styles name.
        child fonts: FontFaces = OFFICE "font-face-decls",
        /// The styles with names that people see.
        child named: Styles = OFFICE "styles",
        /// Those that programs made up for what is in this part: headers and footers. The text has its own.
        child automatic: Styles = OFFICE "automatic-styles",
        /// The pages.
        child master: MasterStyles = OFFICE "master-styles",
    }
}
xml_type! {
    /// Styles. Those of lists, of numbers and the like are `unread`.
    pub struct Styles {
        /// What everything of a family looks like that says nothing else.
        children defaults: DefaultStyle = STYLE "default-style",
        /// Each style.
        children styles: Style = STYLE "style",
        /// How pages are.
        children page_layouts: PageLayout = STYLE "page-layout",
        /// Whether the lines of the text have numbers.
        child line_numbers: LineNumbers = TEXT "linenumbering-configuration",
    }
}
xml_type! {
    /// The numbers in front of the lines. `LibreOffice` writes into every file that there are none.
    pub struct LineNumbers {
        /// Whether they are shown.
        attribute are_shown: bool = TEXT "number-lines",
    }
}
xml_value! {
    /// What a style is for.
    pub enum StyleFamily {
        /// For words.
        Text = "text",
        /// For paragraphs.
        Paragraph = "paragraph",
        /// For sections.
        Section = "section",
        /// For ruby.
        Ruby = "ruby",
        /// For tables.
        Table = "table",
        /// For the columns of a table.
        TableColumn = "table-column",
        /// For the rows of a table.
        TableRow = "table-row",
        /// For the cells of a table.
        TableCell = "table-cell",
        /// For drawings.
        Graphic = "graphic",
        /// For drawings on a slide.
        Presentation = "presentation",
        /// For slides.
        DrawingPage = "drawing-page",
        /// For charts.
        Chart = "chart",
    }
}
xml_type! {
    /// What everything of a family looks like that says nothing else.
    pub struct DefaultStyle {
        /// The family.
        attribute family: StyleFamily = STYLE "family",
        /// What it says of paragraphs.
        child paragraph: ParagraphProperties = STYLE "paragraph-properties",
        /// What it says of words.
        child text: TextProperties = STYLE "text-properties",
    }
}
xml_type! {
    /// A style. What it says of drawings, and of the rows and cells of tables, is `unread`.
    pub struct Style {
        /// The name by which a text refers to it.
        attribute name: String = STYLE "name",
        /// The name a person sees, when that is another one.
        attribute display_name: String = STYLE "display-name",
        /// What it is for.
        attribute family: StyleFamily = STYLE "family",
        /// The style from which it takes what it does not say itself. One of those with names, never an automatic one.
        attribute parent: String = STYLE "parent-style-name",
        /// The list whose numbers or dots its paragraphs have. An empty name says that they have none.
        attribute list_style: String = STYLE "list-style-name",
        /// The kind of page that begins with its paragraphs. An empty name says that none does.
        attribute master_page: String = STYLE "master-page-name",
        /// What it says of paragraphs.
        child paragraph: ParagraphProperties = STYLE "paragraph-properties",
        /// What it says of words.
        child text: TextProperties = STYLE "text-properties",
        /// What it says of sections.
        child section: SectionProperties = STYLE "section-properties",
        /// What it says of tables.
        child table: TableProperties = STYLE "table-properties",
    }
}
xml_type! {
    /// How pages are. Texts, spreadsheets and presentations have the same.
    pub struct PageLayout {
        /// The name by which a [`MasterPage`] refers to it.
        attribute name: String = STYLE "name",
        /// Which pages it is for: `all`, if it does not say, `left`, `right`, or `mirrored`, where the margins of the pages
        /// on the left are those of the pages on the right in a mirror.
        attribute usage: String = STYLE "page-usage",
        /// What it says.
        child properties: PageLayoutProperties = STYLE "page-layout-properties",
        /// The room for its header.
        child header: HeaderFooterStyle = STYLE "header-style",
        /// The room for its footer.
        child footer: HeaderFooterStyle = STYLE "footer-style",
    }
}
xml_type! {
    /// All kinds of pages.
    pub struct MasterStyles {
        /// Each kind.
        children pages: MasterPage = STYLE "master-page",
    }
}
xml_type! {
    /// A kind of page, with its headers and footers. Of a presentation it has the drawings that every slide shows.
    pub struct MasterPage {
        /// Its name.
        attribute name: String = STYLE "name",
        /// How its pages are, by the name of the [`PageLayout`].
        attribute layout: String = STYLE "page-layout-name",
        /// The kind of the page after it, by its name; the same kind, if it does not say.
        attribute next: String = STYLE "next-style-name",
        /// Its headers and footers.
        ordered items: MasterPageItem,
    }
}
xml_choice! {
    /// What a kind of page has.
    pub enum MasterPageItem {
        /// The header of all pages, or of those on the right.
        element Header(HeaderOrFooter) = STYLE "header",
        /// The header of the pages on the left.
        element HeaderLeft(HeaderOrFooter) = STYLE "header-left",
        /// The header of the first page.
        element HeaderFirst(HeaderOrFooter) = STYLE "header-first",
        /// The same, as `LibreOffice` wrote it before it was in the standard.
        element HeaderFirstBefore(HeaderOrFooter) = LOEXT "header-first",
        /// The footer of all pages, or of those on the right.
        element Footer(HeaderOrFooter) = STYLE "footer",
        /// The footer of the pages on the left.
        element FooterLeft(HeaderOrFooter) = STYLE "footer-left",
        /// The footer of the first page.
        element FooterFirst(HeaderOrFooter) = STYLE "footer-first",
        /// The same, as `LibreOffice` wrote it before it was in the standard.
        element FooterFirstBefore(HeaderOrFooter) = LOEXT "footer-first",
    }
}
xml_type! {
    /// A header or a footer.
    pub struct HeaderOrFooter {
        /// Whether it is shown; it is, if it does not say.
        attribute display: bool = STYLE "display",
        /// Its paragraphs. It can have tracked changes of its own, which stand first.
        ordered items: Block,
    }
}

impl DocumentStyles {
    /// What the styles say of the paragraphs in this part, those of headers and footers. For the text, ask
    /// [`BodyReader::style_rules`](crate::BodyReader::style_rules): both parts may have a style `P1`, and these are two.
    #[must_use]
    pub fn rules(&self) -> StyleRules {
        StyleRules::of(self.named.as_ref(), self.automatic.as_ref(), &[self.fonts.as_ref()])
    }

    /// How the pages of the kind `page` are.
    #[must_use]
    pub fn layout_of(&self, page: &MasterPage) -> Option<&PageLayout> {
        let layouts = self
            .automatic
            .iter()
            .chain(&self.named)
            .flat_map(|styles| &styles.page_layouts);
        let name = page.layout.as_ref()?;
        layouts.into_iter().find(|layout| layout.name.as_ref() == Some(name))
    }
}
