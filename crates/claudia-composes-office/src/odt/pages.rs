//! How the pages are, and their headers and footers. claudia has pages of its own, so only what somebody chose for them is a loss.

use std::sync::Arc;

use claudia_odf::{
    BackgroundImage, DocumentStyles, HeaderOrFooter, LineNumbers, MasterPage, MasterPageItem, MasterStyles,
    PageLayoutProperties, SectionProperties, ShownWords, Styles, TextFile, TextStyles,
};
use claudia_office::{LossEffect, LossKind, ReadError};
use claudia_office_package::{StopSignal, Unread};

use super::blocks::OdtText;
use super::meanings::says_a_border_or_background;
use super::parts::{FileContext, all_beside};
use crate::let_go::{LetGo, let_go};
use crate::text_draft::TextDraft;

/// Reads the part with the styles, but for what they say of the text.
pub(super) fn read_styles(
    file: &TextFile<'_>,
    styles: TextStyles,
    stop: &StopSignal,
    text: &mut TextDraft,
) -> Result<(), ReadError> {
    let TextStyles { styles, shown_words } = styles;
    if has_special_pages(&styles, stop)? {
        text.lose_beside(LossKind::PageLayout, LossEffect::Changed, 1);
    }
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
            items,
            unread,
        } = page;
        let_go(LetGo::HowAllLooks, (name, layout));
        all_beside(&unread, text);
        for item in items {
            match item {
                MasterPageItem::Header(margin)
                | MasterPageItem::HeaderLeft(margin)
                | MasterPageItem::HeaderFirst(margin)
                | MasterPageItem::HeaderFirstBefore(margin)
                | MasterPageItem::Footer(margin)
                | MasterPageItem::FooterLeft(margin)
                | MasterPageItem::FooterFirst(margin)
                | MasterPageItem::FooterFirstBefore(margin) => {
                    // Each has the styles of this part, and changes and deletions of its own.
                    let mut context = FileContext::new(file, Arc::clone(&rules), stop.clone());
                    if shows_something(margin, shown_words.clone(), &mut context)? {
                        text.lose_beside(LossKind::HeaderOrFooter, LossEffect::Gone, 1);
                    }
                }
                MasterPageItem::Unread(unread) => all_beside(&[unread], text),
            }
        }
    }
    Ok(())
}

/// Whether a person sees anything in a header or footer. Programs write empty ones too, which are no loss, and keep those that
/// somebody switched off.
fn shows_something(
    margin: HeaderOrFooter,
    words: ShownWords,
    context: &mut FileContext<'_, '_>,
) -> Result<bool, ReadError> {
    let HeaderOrFooter { display, items, unread } = margin;
    // It is read also if nobody sees it, as its pictures are answered for then.
    let mut text = OdtText::new(words, context);
    text.blocks(items)?;
    let draft = text.into_draft()?;
    // What is unknown in it is gone with it.
    let_go(LetGo::ReportedWithTheWhole, unread);
    Ok(display != Some(false) && (draft.has_words() || draft.has_lost_a_thing()))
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

/// Whether the pages are wider than high, or have columns, borders or a background.
fn is_special(page: &PageLayoutProperties) -> bool {
    let has_columns = page.columns.as_ref().is_some_and(claudia_odf::Columns::are_several);
    is_wide(page) || has_columns || has_picture(page.background.as_ref()) || has_border_or_background(&page.unread)
}

fn is_wide(page: &PageLayoutProperties) -> bool {
    let sizes = page
        .width
        .as_deref()
        .and_then(length)
        .zip(page.height.as_deref().and_then(length));
    match sizes {
        Some(((width, unit_of_width), (height, unit_of_height))) if unit_of_width == unit_of_height => width > height,
        _ => page.orientation.as_deref() == Some("landscape"),
    }
}

/// `21cm` as its number and its unit.
fn length(written: &str) -> Option<(f64, &str)> {
    let written = written.trim();
    let unit = written.find(|c: char| c.is_ascii_alphabetic())?;
    let (number, unit) = written.split_at(unit);
    Some((number.trim().parse().ok()?, unit))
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
