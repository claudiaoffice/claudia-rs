//! Text that a file or another device gives and that is shown inside claudia's own sentences, such as a file's name.

/// The first `longest` characters of `text`, without those that nobody can see and that change how the words around them
/// read: control characters, and the marks that turn the direction of writing, which make `Report\u{202e}xcod.exe` look
/// like another file.
pub(crate) fn shown(text: &str, longest: usize) -> String {
    text.chars()
        .filter(|&character| !character.is_control() && !turns_direction(character))
        .take(longest)
        .collect()
}

fn turns_direction(character: char) -> bool {
    matches!(
        character,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}
