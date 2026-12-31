//! Whether a header or a footer holds only the number of the page (D3293): what stands in it, as far as that has to be known.

/// How much is kept of what stands around the numbers: more than claudia itself writes.
const LONGEST: usize = 16;

/// What a text reads as if it is a header or a footer: `n` for the number of the page, `N` for the number of all pages, and what
/// stands around them.
#[derive(Debug, Clone, Default)]
pub(crate) struct NumberLine {
    line: String,
    has_number: bool,
    /// Whether there are letters or digits beside the numbers, or words that a program works out.
    has_words: bool,
    /// Whether a number is in other digits, or counted in another way.
    is_special: bool,
}

/// A field that shows the number of a page, or of all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NumberField {
    /// The number of the page.
    Page,
    /// The number of all pages.
    Pages,
}

impl NumberLine {
    /// Words that no field works out.
    pub(crate) fn say(&mut self, words: &str) {
        self.has_words |= words.chars().any(char::is_alphanumeric);
        self.keep(words);
    }

    fn keep(&mut self, words: &str) {
        let left = LONGEST.saturating_sub(self.line.chars().count());
        self.line.extend(words.chars().take(left));
    }

    /// A number. `is_plain` says whether it is in ordinary digits.
    pub(crate) fn number(&mut self, field: NumberField, is_plain: bool) {
        self.has_number |= field == NumberField::Page;
        self.is_special |= !is_plain;
        self.keep(match field {
            NumberField::Page => "n",
            NumberField::Pages => "N",
        });
    }

    /// Words that a program works out and that are no number of a page.
    pub(crate) fn other_field(&mut self) {
        self.has_words = true;
    }

    /// The same of a box that belongs to this text.
    pub(crate) fn take_in(&mut self, other: &Self) {
        self.has_number |= other.has_number;
        self.has_words |= other.has_words;
        self.is_special |= other.is_special;
        self.keep(&other.line);
    }

    /// Whether the number of the page is all that somebody reads here.
    pub(crate) fn is_only_a_number(&self) -> bool {
        self.has_number && !self.has_words
    }

    /// Whether it reads as claudia writes it, "1 / 3".
    pub(crate) fn reads_as_claudias(&self) -> bool {
        self.is_only_a_number() && !self.is_special && self.line == format!("n{}N", crate::claudias_page::BETWEEN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(around: [&str; 3]) -> NumberLine {
        let mut line = NumberLine::default();
        line.say(around[0]);
        line.number(NumberField::Page, true);
        line.say(around[1]);
        line.number(NumberField::Pages, true);
        line.say(around[2]);
        line
    }

    #[test]
    fn a_line_with_signs_around_a_number_is_only_a_number() {
        for around in [["", " / ", ""], ["– ", "/", " –"], ["\t", " | ", "\n"]] {
            assert!(line(around).is_only_a_number(), "{around:?}");
        }
        for around in [
            ["Page ", " / ", ""],
            ["", " of ", ""],
            ["", "/", " 2027"],
            ["第", "/", ""],
        ] {
            assert!(!line(around).is_only_a_number(), "{around:?}");
        }
        let mut pages_alone = NumberLine::default();
        pages_alone.number(NumberField::Pages, true);
        assert!(!pages_alone.is_only_a_number());
        assert!(!NumberLine::default().is_only_a_number());
    }

    #[test]
    fn only_one_line_reads_as_claudias() {
        assert!(line(["", " / ", ""]).reads_as_claudias());
        for around in [
            ["", "/", ""],
            ["", " / ", "."],
            [" ", " / ", ""],
            ["", " / ", &" ".repeat(40)],
        ] {
            assert!(!line(around).reads_as_claudias(), "{around:?}");
        }
        let mut roman = NumberLine::default();
        roman.number(NumberField::Page, false);
        roman.say(" / ");
        roman.number(NumberField::Pages, true);
        assert!(roman.is_only_a_number() && !roman.reads_as_claudias());
    }

    #[test]
    fn a_box_belongs_to_the_line_it_stands_in() {
        let mut around = NumberLine::default();
        around.take_in(&line(["", " / ", ""]));
        assert!(around.reads_as_claudias());
        let mut words = NumberLine::default();
        words.say("Draft");
        around.take_in(&words);
        assert!(!around.is_only_a_number());
        let mut date = line(["", " / ", ""]);
        date.other_field();
        assert!(!date.is_only_a_number());
        let mut special = NumberLine::default();
        special.number(NumberField::Page, false);
        let mut around = NumberLine::default();
        around.take_in(&special);
        around.say(" / ");
        around.number(NumberField::Pages, true);
        assert!(!around.reads_as_claudias());
    }
}
