//! A paragraph as a plain value, and which characters it holds (D3248).

/// A line break inside a paragraph, which starts a line and no paragraph.
const LINE_BREAK: char = '\n';

/// A paragraph of plain text, in the one form it is kept in (D3248): its text holds no paragraph break, a line break in it
/// is `\n`, and of the other control characters it holds only the tab.
#[derive(Clone, PartialEq, Eq, Default, Hash)]
pub struct ExchangeParagraph {
    text: String,
}

impl ExchangeParagraph {
    /// The paragraph that reads `text`. Every character that breaks a line or a paragraph becomes one `\n`, a carriage
    /// return with the line feed after it too, since what is one paragraph in a file stays one. Characters nobody can
    /// see and no office file can hold, the other control characters, U+FFFE and U+FFFF, are left out. Everything else
    /// stays as it is.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let mut kept = String::with_capacity(text.len());
        let mut after_return = false;
        for character in text.chars() {
            if breaks_a_line(character) {
                if !(after_return && character == '\n') {
                    kept.push(LINE_BREAK);
                }
            } else if !is_left_out(character) {
                kept.push(character);
            }
            after_return = character == '\r';
        }
        Self { text: kept }
    }

    /// Its text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Debug for ExchangeParagraph {
    /// Leaves the text out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExchangeParagraph")
            .field("bytes", &self.text.len())
            .finish_non_exhaustive()
    }
}

/// Whether `character` starts a line: line feed, vertical tab, form feed, carriage return, next line, and Unicode's
/// separators of lines and paragraphs.
fn breaks_a_line(character: char) -> bool {
    matches!(character, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn is_left_out(character: char) -> bool {
    character != '\t' && (character.is_control() || matches!(character, '\u{fffe}' | '\u{ffff}'))
}
