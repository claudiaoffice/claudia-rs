//! How the pages are, and their headers and footers. The document has the page that the text begins with; what somebody chose
//! beyond that is a loss.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use claudia_exchange::PageSetup;
use claudia_odf::{
    BackgroundImage, DocumentStyles, HeaderFooterStyle, HeaderOrFooter, LineNumbers, MasterPage, MasterPageItem,
    MasterStyles, PageLayout, PageLayoutProperties, SectionProperties, ShownWords, Styles, TextFile, TextStyles,
};
use claudia_office::{LengthInFile, LossEffect, LossKind, PageInFile, ReadError};
use claudia_office_package::{StopSignal, Unread, length_in_mpt};

use super::blocks::OdtText;
use super::meanings::says_a_border_or_background;
use super::number_look::looks_as_claudias;
use super::parts::{FileContext, all_beside};
use crate::let_go::{LetGo, let_go};
use crate::pages_of_text::{InMargin, PagesOfText};
use crate::text_draft::TextDraft;

/// The kind of page that a text begins with if it names none, by its name.
const STANDARD: &str = "Standard";

/// Which kinds of pages the text names, as far as it was read.
#[derive(Debug, Default)]
pub(super) struct NamedPages {
    /// The one that it begins with.
    first: Option<String>,
    /// Those that begin later.
    later: BTreeSet<String>,
    /// Whether a page has another number than the next one.
    are_counted_otherwise: bool,
}

impl NamedPages {
    /// The kind `page` begins with a paragraph or a table, and with the number `number`, if it says one.
    pub(super) fn begin(&mut self, page: Option<&str>, number: Option<&str>, is_at_start: bool) {
        self.are_counted_otherwise |= number.is_some_and(|number| !is_at_start || number != "1");
        match page {
            Some(page) if is_at_start => self.first = Some(page.to_owned()),
            Some(page) if !self.later.contains(page) => {
                self.later.insert(page.to_owned());
            }
            _ => {}
        }
    }
}

/// Reads the part with the styles, but for what they say of the text. Gives the page of the document, for a text that names the
/// pages `named_pages`.
pub(super) fn read_styles(
    file: &TextFile<'_>,
    styles: TextStyles,
    named_pages: &NamedPages,
    stop: &StopSignal,
    text: &mut TextDraft,
) -> Result<PageSetup, ReadError> {
    let TextStyles { styles, shown_words } = styles;
    if has_special_pages(&styles, stop)? {
        text.lose_beside(LossKind::PageLayout, LossEffect::Changed, 1);
    }
    let used = used_pages(&styles, named_pages, stop)?;
    let mut pages_of_text = read_used(&styles, &used, stop)?;
    let rules = Arc::new(styles.rules());
    let DocumentStyles {
        version,
        fonts,
        named,
        automatic,
        master,
        unread,
    } = styles;
    let_go(LetGo::ForThePrograms, version);
    // Whether a paragraph or a word has one of them is asked there.
    let_go(LetGo::AskedForTheLook, (fonts, named, automatic));
    all_beside(&unread, text);
    let MasterStyles { pages, unread } = master.unwrap_or_default();
    all_beside(&unread, text);
    for page in pages {
        stop.check()?;
        let MasterPage {
            name,
            layout,
            next,
            items,
            unread,
        } = page;
        let_go(LetGo::HowAllLooks, (layout, next));
        all_beside(&unread, text);
        let mut margins = MarginsOfPage::default();
        let read = |margin, text: &mut TextDraft| {
            // Each has the styles of this part, and changes and deletions of its own.
            let mut context = FileContext::new(file, Arc::clone(&rules), stop.clone());
            let shown = in_margin(margin, shown_words.clone(), &mut context)?;
            if shown == Some(InMargin::Something) {
                text.lose_beside(LossKind::HeaderOrFooter, LossEffect::Gone, 1);
            }
            Ok::<_, ReadError>(shown)
        };
        for item in items {
            match item {
                MasterPageItem::Header(margin) => margins.all_pages.0 = read(margin, text)?,
                MasterPageItem::HeaderLeft(margin) => margins.left_pages.0 = read(margin, text)?,
                MasterPageItem::HeaderFirst(margin) | MasterPageItem::HeaderFirstBefore(margin) => {
                    margins.first_page.0 = read(margin, text)?;
                }
                MasterPageItem::Footer(margin) => margins.all_pages.1 = read(margin, text)?,
                MasterPageItem::FooterLeft(margin) => margins.left_pages.1 = read(margin, text)?,
                MasterPageItem::FooterFirst(margin) | MasterPageItem::FooterFirstBefore(margin) => {
                    margins.first_page.1 = read(margin, text)?;
                }
                MasterPageItem::Unread(unread) => all_beside(&[unread], text),
            }
        }
        if name.is_some_and(|name| used.contains(&name)) {
            margins.tell(&mut pages_of_text);
        }
    }
    if named_pages.are_counted_otherwise {
        pages_of_text.count_otherwise();
    }
    Ok(pages_of_text.finish(text))
}

/// The headers and footers of a kind of page. `None` where it has none, or one that is switched off, so that those of all its
/// pages count.
#[derive(Debug, Default)]
struct MarginsOfPage {
    /// Header and footer of all pages, or of those on the right.
    all_pages: (Option<InMargin>, Option<InMargin>),
    /// Of the pages on the left.
    left_pages: (Option<InMargin>, Option<InMargin>),
    first_page: (Option<InMargin>, Option<InMargin>),
}

impl MarginsOfPage {
    fn tell(&self, pages: &mut PagesOfText) {
        for (header, footer) in [self.all_pages, self.left_pages, self.first_page] {
            let (header, footer) = (header.or(self.all_pages.0), footer.or(self.all_pages.1));
            pages.have(header.unwrap_or_default(), footer.unwrap_or_default());
        }
    }
}

/// The names of the kinds of pages that the text comes to, from the one that it begins with on: those that it names, and those that
/// follow them. Whether a text is long enough for the second page nobody knows here.
fn used_pages(styles: &DocumentStyles, named: &NamedPages, stop: &StopSignal) -> Result<UsedPages, ReadError> {
    let kinds = styles.master.iter().flat_map(|master| &master.pages);
    let by_name: BTreeMap<&str, &MasterPage> = kinds
        .clone()
        .filter_map(|page| Some((page.name.as_deref()?, page)))
        .collect();
    let named_first = named.first.as_deref().filter(|name| by_name.contains_key(name));
    let any = || kinds.clone().find_map(|page| page.name.as_deref());
    let first = named_first
        .or_else(|| by_name.contains_key(STANDARD).then_some(STANDARD))
        .or_else(any);
    let mut used = UsedPages::default();
    for start in first.into_iter().chain(named.later.iter().map(String::as_str)) {
        let mut next = Some(start);
        // Those that follow a page that was here before are here, too.
        while let Some(page) = next.and_then(|name| by_name.get(name))
            && let Some(name) = page.name.as_ref()
            && used.names.insert(name.clone())
        {
            stop.check()?;
            used.in_order.push(name.clone());
            next = page.next.as_deref();
        }
    }
    Ok(used)
}

/// The names of the kinds of pages that a text comes to.
#[derive(Debug, Default)]
struct UsedPages {
    in_order: Vec<String>,
    names: BTreeSet<String>,
}

impl UsedPages {
    fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}

/// What the kinds of pages say that the text comes to, but for what stands in their headers and footers.
fn read_used(styles: &DocumentStyles, used: &UsedPages, stop: &StopSignal) -> Result<PagesOfText, ReadError> {
    let kinds = styles.master.iter().flat_map(|master| &master.pages);
    let by_name: BTreeMap<&str, &MasterPage> = kinds.filter_map(|page| Some((page.name.as_deref()?, page))).collect();
    let layouts = [&styles.named, &styles.automatic]
        .into_iter()
        .flatten()
        .flat_map(|styles| &styles.page_layouts);
    // Of two with one name the automatic one counts, as for whoever asks for the layout of a page.
    let layouts: BTreeMap<&str, &PageLayout> = layouts
        .filter_map(|layout| Some((layout.name.as_deref()?, layout)))
        .collect();
    let mut pages = PagesOfText::default();
    for name in &used.in_order {
        stop.check()?;
        let Some(page) = by_name.get(name.as_str()) else {
            continue;
        };
        let layout = page.layout.as_deref().and_then(|name| layouts.get(name));
        let is_first = pages.is_empty();
        pages.take_in(&page_in_file(page, layout.copied()));
        let Some(layout) = layout else { continue };
        if is_first && layout.usage.as_deref() == Some("mirrored") {
            pages.mirror();
        }
        let digits = layout
            .properties
            .as_ref()
            .and_then(|properties| properties.number_format.as_deref());
        if digits.is_some_and(|digits| digits != "1") {
            pages.count_otherwise();
        }
    }
    Ok(pages)
}

/// The page of the kind `page` with this layout. Its margins reach to the text, as in a Word file: a header stands below the
/// margin of `OpenDocument`, and a footer above it.
fn page_in_file(page: &MasterPage, layout: Option<&PageLayout>) -> PageInFile {
    let Some(said) = layout.and_then(|layout| layout.properties.as_ref()) else {
        return PageInFile::default();
    };
    let length = |written: &Option<String>| LengthInFile::of(written.as_deref(), length_in_mpt);
    let of_side = |side: &Option<String>| length(if side.is_some() { side } else { &said.margin });
    let mut in_file = PageInFile {
        width: length(&said.width),
        height: length(&said.height),
        lies_across: said.orientation.as_deref() == Some("landscape"),
        top: of_side(&said.margin_top),
        right: of_side(&said.margin_right),
        bottom: of_side(&said.margin_bottom),
        left: of_side(&said.margin_left),
    };
    let (mut has_header, mut has_footer) = (false, false);
    for item in &page.items {
        if let MasterPageItem::Header(header) = item {
            has_header |= header.display != Some(false);
        }
        if let MasterPageItem::Footer(footer) = item {
            has_footer |= footer.display != Some(false);
        }
    }
    let of_default = PageSetup::default().margins();
    if has_header {
        in_file.top = with_room(
            in_file.top,
            of_default.top,
            layout.and_then(|layout| layout.header.as_ref()),
        );
    }
    if has_footer {
        in_file.bottom = with_room(
            in_file.bottom,
            of_default.bottom,
            layout.and_then(|layout| layout.footer.as_ref()),
        );
    }
    in_file
}

/// The margin `margin`, or `default` if the file does not say it, with the room for a header or a footer beside it. How high one is
/// that only says how high it is at least, depends on its words; it is taken to be that high.
fn with_room(margin: LengthInFile, default: u32, room: Option<&HeaderFooterStyle>) -> LengthInFile {
    let properties = room.and_then(|room| room.properties.as_ref());
    let height = properties.and_then(|properties| properties.height.as_deref().or(properties.min_height.as_deref()));
    match (margin, LengthInFile::of(height, length_in_mpt)) {
        (margin, LengthInFile::Unsaid) => margin,
        (LengthInFile::Unsaid, LengthInFile::Mpt(height)) => LengthInFile::Mpt(i64::from(default) + height),
        (LengthInFile::Mpt(margin), LengthInFile::Mpt(height)) => LengthInFile::Mpt(margin + height),
        (LengthInFile::Unreadable, _) | (_, LengthInFile::Unreadable) => LengthInFile::Unreadable,
    }
}

/// What a person sees in a header or footer; `None` if it is switched off. Programs write empty ones too, which are no loss.
fn in_margin(
    margin: HeaderOrFooter,
    words: ShownWords,
    context: &mut FileContext<'_, '_>,
) -> Result<Option<InMargin>, ReadError> {
    let HeaderOrFooter { display, items, unread } = margin;
    let looks_as_claudias = looks_as_claudias(&items, &context.rules);
    // It is read also if nobody sees it, as its pictures are answered for then.
    let mut text = OdtText::new(words, context);
    text.blocks(items)?;
    let draft = text.into_draft()?;
    // What is unknown in it is gone with it.
    let_go(LetGo::ReportedWithTheWhole, unread);
    Ok((display != Some(false)).then(|| draft.in_margin(looks_as_claudias)))
}

fn has_special_pages(styles: &DocumentStyles, stop: &StopSignal) -> Result<bool, ReadError> {
    for page in styles.master.iter().flat_map(|master| &master.pages) {
        // A made file can have very many of both, and each page has to find its layout.
        stop.check()?;
        let layout = styles.layout_of(page).and_then(|layout| layout.properties.as_ref());
        if layout.is_some_and(is_special) {
            return Ok(true);
        }
    }
    let has_line_numbers = |styles: &Styles| {
        let numbers: Option<&LineNumbers> = styles.line_numbers.as_ref();
        // The standard has them where a file says nothing, but no program shows them then.
        numbers.is_some_and(|numbers| numbers.are_shown == Some(true))
    };
    Ok(styles.named.as_ref().is_some_and(has_line_numbers))
}

/// Whether the pages have columns, borders, a background or room for the binding.
fn is_special(page: &PageLayoutProperties) -> bool {
    let has_columns = page.columns.as_ref().is_some_and(claudia_odf::Columns::are_several);
    // What is no length may have been some room.
    let has_room_for_binding = page
        .gutter
        .as_deref()
        .is_some_and(|gutter| length_in_mpt(gutter) != Some(0));
    has_columns
        || has_room_for_binding
        || has_picture(page.background.as_ref())
        || has_border_or_background(&page.unread)
}

fn has_border_or_background(unread: &[Unread]) -> bool {
    unread.iter().any(says_a_border_or_background)
}

/// Whether a section of the text, whose styles these are, has a background.
pub(super) fn has_special_sections(automatic: &Styles) -> bool {
    let of_sections = automatic.styles.iter().filter_map(|style| style.section.as_ref());
    let mut of_sections = of_sections.into_iter();
    of_sections.any(|section: &SectionProperties| {
        has_picture(section.background.as_ref()) || has_border_or_background(&section.unread)
    })
}

fn has_picture(background: Option<&BackgroundImage>) -> bool {
    background.is_some_and(BackgroundImage::is_there)
}
