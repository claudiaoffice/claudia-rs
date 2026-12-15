//! Decision numbers cited in a text: `D177`, never part of a range such as `D3000–D3019`.

use std::ops::RangeInclusive;

/// The decision numbers cited in `text`, in order, ranges left out.
#[must_use]
pub fn cited(text: &str) -> Vec<u32> {
    let mut numbers = Vec::new();
    let mut previous_was_range_start = false;
    for token in tokens(text) {
        match token {
            Token::Number(number) if !previous_was_range_start => numbers.push(number),
            Token::RangeStart(_) => previous_was_range_start = true,
            Token::Number(_) => previous_was_range_start = false,
        }
    }
    numbers
}

/// The ranges written as `D<first>–D<last>` (en dash or hyphen) in `text`, in order.
#[must_use]
pub fn ranges(text: &str) -> Vec<RangeInclusive<u32>> {
    let mut found = Vec::new();
    let mut start = None;
    for token in tokens(text) {
        match (token, start.take()) {
            (Token::RangeStart(first), _) => start = Some(first),
            (Token::Number(last), Some(first)) => found.push(first..=last),
            (Token::Number(_), None) => {}
        }
    }
    found
}

/// A `D<number>` in a text: on its own, or the first of a range (`D3000–` or `D3000-` before another one).
#[derive(Debug, Clone, Copy)]
enum Token {
    Number(u32),
    RangeStart(u32),
}

fn tokens(text: &str) -> impl Iterator<Item = Token> + '_ {
    let mut from = 0;
    std::iter::from_fn(move || {
        loop {
            let at = from + text[from..].find('D')?;
            let (digits, after) = split_digits(&text[at + 1..]);
            from = at + 1 + digits.len();
            if let Some(token) = token(text[..at].chars().next_back(), digits, after) {
                return Some(token);
            }
        }
    })
}

/// The token a `D` makes, given the character before it, the digits after it and the text after those.
fn token(preceding: Option<char>, digits: &str, after: &str) -> Option<Token> {
    let stands_alone = !preceding.is_some_and(is_word_char) && !after.chars().next().is_some_and(is_word_char);
    if !stands_alone || !(1..=MAX_DIGITS).contains(&digits.len()) {
        return None;
    }
    let number = digits.parse().ok()?;
    if starts_another_number(after) {
        Some(Token::RangeStart(number))
    } else {
        Some(Token::Number(number))
    }
}

fn split_digits(text: &str) -> (&str, &str) {
    let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    text.split_at(end)
}

fn starts_another_number(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('–').or_else(|| text.strip_prefix('-')) else {
        return false;
    };
    rest.strip_prefix('D')
        .is_some_and(|digits| digits.starts_with(|c: char| c.is_ascii_digit()))
}

/// Decision numbers have four digits at most; a longer number after `D` is something else.
const MAX_DIGITS: usize = 4;

/// Whether `c` makes a `D` part of a longer word; `#` too, so that colours such as `#D300` are no citations.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '#'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_numbers_cited_in_prose_and_code() {
        assert_eq!(cited("as D177 says; see also D45."), vec![177, 45]);
        assert_eq!(cited("let x = 1; // D3001"), vec![3001]);
        assert_eq!(cited("decisions: \"D177, D178\""), vec![177, 178]);
    }

    #[test]
    fn leaves_out_words_that_only_look_like_citations() {
        assert_eq!(cited("ODD177 3D7 D D_1 Dx12 D12x"), Vec::<u32>::new());
    }

    #[test]
    fn leaves_out_colours_and_numbers_too_long_for_a_decision() {
        assert_eq!(cited("color: #D35450; #D300; D30000 but D3000"), vec![3000]);
    }

    #[test]
    fn finds_a_citation_right_after_a_word_that_is_not_one() {
        assert_eq!(cited("DD3000 D3001 xD3002 D12D3003 (D3004)"), vec![3001, 3004]);
    }

    #[test]
    fn leaves_out_ranges() {
        assert_eq!(cited("D3000–D3019 and D2601-D2700, but D12"), vec![12]);
    }

    #[test]
    fn reads_ranges_with_an_en_dash_or_a_hyphen() {
        assert_eq!(
            ranges("| D3000–D3019 | E18.0 |\n| D3020-D3039 | E18.1 |"),
            vec![3000..=3019, 3020..=3039]
        );
    }

    #[test]
    fn reads_no_range_from_a_single_number() {
        assert_eq!(ranges("D3000 alone"), vec![]);
    }
}
