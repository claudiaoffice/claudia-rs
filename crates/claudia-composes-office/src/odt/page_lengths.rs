//! How large a page of an `OpenDocument` file is, and how far its text is from each edge.

use claudia_exchange::PageSetup;
use claudia_odf::{HeaderFooterStyle, MasterPage, MasterPageItem, PageLayout, PageLayoutProperties};
use claudia_office::{LengthInFile, PageInFile};
use claudia_office_package::length_in_mpt;

/// The page of the kind `page` with this layout. Its margins reach to the text, as in a Word file: in `OpenDocument` a border with the
/// room beside it, and a header or a footer, stand between the margin and the text. How wide the line of a border is, is gone with it.
pub(super) fn page_in_file(page: &MasterPage, layout: Option<&PageLayout>) -> PageInFile {
    let Some((layout, said)) = layout.and_then(|layout| Some((layout, layout.properties.as_ref()?))) else {
        return PageInFile::default();
    };
    let of_default = PageSetup::default().margins();
    let top = Edge {
        margin: said.margin_top.as_ref(),
        padding: said.padding_top.as_ref(),
        default: of_default.top,
    };
    let right = Edge {
        margin: said.margin_right.as_ref(),
        padding: said.padding_right.as_ref(),
        default: of_default.right,
    };
    let bottom = Edge {
        margin: said.margin_bottom.as_ref(),
        padding: said.padding_bottom.as_ref(),
        default: of_default.bottom,
    };
    let left = Edge {
        margin: said.margin_left.as_ref(),
        padding: said.padding_left.as_ref(),
        default: of_default.left,
    };
    let has_header = page
        .items
        .iter()
        .any(|item| matches!(item, MasterPageItem::Header(header) if header.display != Some(false)));
    let has_footer = page
        .items
        .iter()
        .any(|item| matches!(item, MasterPageItem::Footer(footer) if footer.display != Some(false)));
    let header = layout.header.as_ref().filter(|_| has_header);
    let footer = layout.footer.as_ref().filter(|_| has_footer);
    PageInFile {
        width: length(said.width.as_ref()),
        height: length(said.height.as_ref()),
        lies_across: said.orientation.as_deref() == Some("landscape"),
        top: with(top.to_text(said), top.default, height_of(header)),
        right: right.to_text(said),
        bottom: with(bottom.to_text(said), bottom.default, height_of(footer)),
        left: without_binding(left.to_text(said), said.gutter.as_ref()),
    }
}

/// What a layout says of one side of the page.
struct Edge<'p> {
    margin: Option<&'p String>,
    padding: Option<&'p String>,
    /// The margin if nothing is said.
    default: u32,
}

impl Edge<'_> {
    /// From the edge of the paper over the margin and the room beside a border to what is on the page. What the side does not say
    /// itself holds for all sides.
    fn to_text(&self, said: &PageLayoutProperties) -> LengthInFile {
        let margin = length(self.margin.or(said.margin.as_ref()));
        let padding = length(self.padding.or(said.padding.as_ref()));
        with(margin, self.default, padding)
    }
}

fn length(written: Option<&String>) -> LengthInFile {
    LengthInFile::of(written, |written| length_in_mpt(written))
}

/// The margin `margin`, or `default` if the file does not say it, with `more` beside it.
fn with(margin: LengthInFile, default: u32, more: LengthInFile) -> LengthInFile {
    match (margin, more) {
        (margin, LengthInFile::Unsaid) => margin,
        (LengthInFile::Unsaid, LengthInFile::Mpt(more)) => LengthInFile::Mpt(i64::from(default) + more),
        (LengthInFile::Mpt(margin), LengthInFile::Mpt(more)) => LengthInFile::Mpt(margin + more),
        (LengthInFile::Unreadable, _) | (_, LengthInFile::Unreadable) => LengthInFile::Unreadable,
    }
}

/// How high a header or a footer is. If the file only says how high it is at least, it depends on its words, and is taken to be that
/// high.
fn height_of(room: Option<&HeaderFooterStyle>) -> LengthInFile {
    let properties = room.and_then(|room| room.properties.as_ref());
    length(properties.and_then(|properties| properties.height.as_ref().or(properties.min_height.as_ref())))
}

/// The margin on the left without the room for the binding, which `LibreOffice` counts into it.
fn without_binding(margin: LengthInFile, gutter: Option<&String>) -> LengthInFile {
    if let (LengthInFile::Mpt(margin), LengthInFile::Mpt(gutter)) = (margin, length(gutter))
        && (0..=margin).contains(&gutter)
    {
        return LengthInFile::Mpt(margin - gutter);
    }
    margin
}
