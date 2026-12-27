//! What other devices and their documents are called, as this device shows it: such a name comes from someone unknown.

use crate::connection::wire::NAME_LIMIT;

/// `name` as a page shows it: at most [`NAME_LIMIT`] characters, on one line, and without the invisible characters that
/// turn the direction of the text around it, with which a name could make the question it stands in say something else.
pub(crate) fn shown_name(name: &str) -> String {
    let shown: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let shown: String = shown.chars().filter(|&c| !turns_text(c)).take(NAME_LIMIT).collect();
    shown.trim().to_owned()
}

/// Whether `c` is one of Unicode's invisible marks of direction, or a separator of lines.
fn turns_text(c: char) -> bool {
    matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_line_that_reads_in_its_own_direction() {
        assert_eq!(shown_name("  Ana's laptop \n"), "Ana's laptop");
        assert_eq!(shown_name("Ana\nAccept\u{202e}!"), "Ana Accept!");
        assert_eq!(shown_name("מחשב של אנה"), "מחשב של אנה");
        assert_eq!(shown_name(&"a".repeat(300)).len(), NAME_LIMIT);
        assert_eq!(shown_name("\u{2066}\u{2069}"), "");
    }
}
