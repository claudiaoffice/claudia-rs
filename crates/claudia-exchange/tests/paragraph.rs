//! Which characters a paragraph of an import or export holds (D3248).

use claudia_exchange::ExchangeParagraph;
use proptest::prelude::*;

fn kept(text: &str) -> String {
    ExchangeParagraph::new(text).text().to_owned()
}

#[test]
fn whatever_breaks_a_line_or_paragraph_is_one_line_break() {
    for breaking in ["\n", "\r", "\r\n", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}"] {
        assert_eq!(kept(&format!("a{breaking}b")), "a\nb", "{breaking:?}");
    }
    assert_eq!(kept("a\n\nb\r\n\r\nc\r\rd\n\re"), "a\n\nb\n\nc\n\nd\n\ne");
}

#[test]
fn control_characters_and_what_no_file_can_hold_are_left_out_but_the_tab() {
    assert_eq!(
        kept("a\0\u{1}\u{8}\u{e}\u{1f}\u{7f}\u{80}\u{9f}\u{fffe}\u{ffff}b"),
        "ab"
    );
    assert_eq!(kept("a\tb"), "a\tb");
}

/// Neither composed anew nor trimmed: soft hyphens, joiners and marks of direction change how words read.
#[test]
fn everything_else_stays_as_it_is() {
    let text = "  e\u{301} é \u{ad}\u{a0}\u{200b}\u{200d}\u{200f}\u{feff}\u{fffd} 👩‍👩‍👧 ";
    assert_eq!(kept(text), text);
}

#[test]
fn a_paragraph_keeps_its_words_out_of_the_logs() {
    let said = format!("{:?}", ExchangeParagraph::new("secret"));
    assert_eq!(said, "ExchangeParagraph { bytes: 6, .. }");
}

proptest! {
    #[test]
    fn a_paragraph_made_of_a_paragraphs_text_is_the_same(text in any::<String>()) {
        let paragraph = ExchangeParagraph::new(&text);
        prop_assert_eq!(ExchangeParagraph::new(paragraph.text()), paragraph);
    }
}
