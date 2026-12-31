//! The text an export writes: what one window shows (E18.10), its author's pending words and the previews of what others type
//! included. Reading it changes nothing: a live session goes on, and the history stays as it is.

use std::collections::HashMap;

use claudia_composes::ExchangeText;
use claudia_core::replication::{Dot, PARAGRAPH_BREAK};
use claudia_core::storage::Store;
use claudia_exchange::ExchangeParagraph;

use super::DocumentHost;
use super::shown_text::ShownChar;
use crate::host::{TypingPreview, WindowCharId, WindowId};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The text `window` shows now, and the page of the document; `None` when it is not attached, as while the document is locked.
    #[must_use]
    pub fn text_to_export(&self, window: WindowId) -> Option<ExchangeText> {
        let held = self.shown.held_by(window)?;
        let previews: Vec<&TypingPreview> = self.previews.shown_to(window).collect();
        Some(as_drawn(held, &previews).on_page(self.page()))
    }
}

/// A preview over the characters a window holds.
struct Overlay<'a> {
    /// Before which character its words stand.
    at: usize,
    /// The first character after those it replaces.
    until: usize,
    text: &'a str,
}

/// The characters `held` with `previews` drawn over them as the web does it (`windowMarks` and `editorMarks` in
/// `web/app/lib/protocol-4`): a preview's words in place of those it replaces, which end with their paragraph; one whose
/// characters the window doesn't hold is not drawn.
fn as_drawn(held: &[ShownChar], previews: &[&TypingPreview]) -> ExchangeText {
    let mut overlays = overlays(held, previews);
    // Walked once beside the characters; those at one place stay in their order.
    overlays.sort_by_key(|overlay| overlay.at);
    let mut overlays = overlays.into_iter().peekable();
    let mut paragraphs = Vec::new();
    let mut words = String::new();
    // What stands before the first break belongs to the first paragraph (D3073).
    let mut begun = false;
    let mut replaced_until = 0;
    for index in 0..=held.len() {
        while let Some(overlay) = overlays.next_if(|overlay| overlay.at == index) {
            words.push_str(overlay.text);
            replaced_until = replaced_until.max(overlay.until);
        }
        let Some(shown) = held.get(index) else {
            break;
        };
        if shown.character == PARAGRAPH_BREAK {
            if begun {
                paragraphs.push(ExchangeParagraph::new(&words));
                words.clear();
            }
            begun = true;
            replaced_until = 0;
        } else if index >= replaced_until {
            words.push(shown.character);
        }
    }
    paragraphs.push(ExchangeParagraph::new(&words));
    ExchangeText::new(paragraphs)
}

/// Where `previews` stand over `held`.
fn overlays<'a>(held: &[ShownChar], previews: &[&'a TypingPreview]) -> Vec<Overlay<'a>> {
    let named = previews.iter().flat_map(|preview| {
        let (first, last) = preview.char_range.unzip();
        [preview.after, first, last].into_iter().flatten()
    });
    let mut places: HashMap<Dot, Option<usize>> = named.map(|dot| (dot, None)).collect();
    if places.is_empty() && previews.is_empty() {
        return Vec::new();
    }
    for (index, shown) in held.iter().enumerate() {
        if let WindowCharId::Real(dot) = shown.id
            && let Some(place) = places.get_mut(&dot)
        {
            *place = Some(index);
        }
    }
    let place = |dot: Dot| places.get(&dot).copied().flatten();
    let overlay = |preview: &&'a TypingPreview| {
        let (at, until) = match (preview.char_range, preview.after) {
            (Some((first, last)), _) => {
                let (first, last) = (place(first)?, place(last)?);
                (first <= last).then_some((first, last + 1))?
            }
            (None, Some(after)) => {
                let after = place(after)? + 1;
                (after, after)
            }
            // The head of the text is the start of its first paragraph, right after its break.
            (None, None) => (held.len().min(1), held.len().min(1)),
        };
        let text = preview.text.as_str();
        Some(Overlay { at, until, text })
    };
    previews.iter().filter_map(overlay).collect()
}

#[cfg(test)]
mod tests;
