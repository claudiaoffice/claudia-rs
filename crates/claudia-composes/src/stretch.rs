//! The stretch a lock session holds: words on each side of the caret, in the caret's paragraph only (D3121).

use std::ops::Range;

use claudia_core::replication::PARAGRAPH_BREAK;

/// The visible characters a session holds around `around` in `text`: `radius` words before its start and after its
/// end, cut where a visible paragraph break stands, so that no break is inside the stretch (D3121). The break of the
/// caret's paragraph then is the character before the stretch, which the session holds as well (D3068). `around` must
/// hold no break.
pub(crate) fn stretch(text: &[char], around: Range<usize>, radius: usize) -> Range<usize> {
    words_before(text, around.start, radius)..words_after(text, around.end, radius)
}

/// The position `words` words before `position`, but not before a paragraph break.
fn words_before(text: &[char], mut position: usize, words: usize) -> usize {
    let at = |position: usize| text.get(position.wrapping_sub(1)).copied();
    for _ in 0..words {
        while at(position).is_some_and(is_space) {
            position -= 1;
        }
        while at(position).is_some_and(is_letter) {
            position -= 1;
        }
    }
    position
}

/// The position `words` words after `position`, but not past a paragraph break.
fn words_after(text: &[char], mut position: usize, words: usize) -> usize {
    let at = |position: usize| text.get(position).copied();
    for _ in 0..words {
        while at(position).is_some_and(is_space) {
            position += 1;
        }
        while at(position).is_some_and(is_letter) {
            position += 1;
        }
    }
    position
}

/// Whether `character` is white space between words, a paragraph break not counted.
fn is_space(character: char) -> bool {
    character.is_whitespace() && character != PARAGRAPH_BREAK
}

/// Whether `character` belongs to a word.
fn is_letter(character: char) -> bool {
    !character.is_whitespace()
}
