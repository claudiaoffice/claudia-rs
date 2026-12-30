//! Whether a page number looks as claudia writes it: small, pale and in the middle.

use claudia_odf::{Block, LookProperty, ParagraphItem, StyleRules};

use crate::claudias_page::{NUMBER_COLOR, NUMBER_SIZE};

/// What is known of the look of words so far, from the paragraph inwards.
#[derive(Debug, Clone, Copy, Default)]
struct NumberLook {
    is_centred: bool,
    is_small: bool,
    is_pale: bool,
}

impl NumberLook {
    /// This look with `more` in it; `None` when something of that is no look of claudia's page numbers.
    fn with(mut self, more: &[LookProperty]) -> Option<Self> {
        for LookProperty { name, value } in more {
            match name.local.as_str() {
                "text-align" if value == "center" => self.is_centred = true,
                "font-size" if *value == format!("{NUMBER_SIZE}pt") => self.is_small = true,
                "color"
                    if value
                        .strip_prefix('#')
                        .is_some_and(|color| color.eq_ignore_ascii_case(NUMBER_COLOR)) =>
                {
                    self.is_pale = true;
                }
                // The size of letters of other writings, of which there are none.
                "font-size-asian" | "font-size-complex" => {}
                _ => return None,
            }
        }
        Some(self)
    }

    fn is_claudias(self) -> bool {
        self.is_centred && self.is_small && self.is_pale
    }
}

/// Whether what `items` have in them looks as claudia writes page numbers.
pub(super) fn looks_as_claudias(items: &[Block], rules: &StyleRules) -> bool {
    let [Block::Paragraph(paragraph)] = items else {
        return false;
    };
    let look = rules
        .own_look(paragraph)
        .and_then(|own| NumberLook::default().with(own));
    look.is_some_and(|look| words_look_so(&paragraph.items, look, rules))
}

fn words_look_so(items: &[ParagraphItem], around: NumberLook, rules: &StyleRules) -> bool {
    items.iter().all(|item| {
        if let ParagraphItem::Span(span) = item {
            let look = rules.span_own_look(span).and_then(|own| around.with(own));
            look.is_some_and(|look| words_look_so(&span.items, look, rules))
        } else {
            // What it is, the line of numbers says.
            around.is_claudias()
        }
    })
}
