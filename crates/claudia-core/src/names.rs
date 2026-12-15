//! Names of things (D550, D551): what a name is, when two names are the same, and the name a new thing gets.
//!
//! Objects, slides and sheets of one document share one namespace, so that a person who says "figure 1" always means
//! one thing. This module is the rule alone: pure functions on text. It keeps the behaviour of `claudia_core.names`
//! of the Python core at 52af93e, whose tests run against it through the `PyO3` loop.

use std::collections::HashSet;

/// The longest name a thing may have, in characters.
pub const MAX_THING_NAME: usize = 60;

/// Why a text cannot be a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    /// It has a control character.
    ControlCharacter,
    /// It has no text but white space.
    Empty,
    /// It has more than `limit` characters once cleaned.
    TooLong {
        /// The most a name may have, [`MAX_THING_NAME`].
        limit: usize,
    },
}

/// White space as Python's `str.split()` sees it: Unicode's, and the four separators U+001C to U+001F, which Rust's
/// `char::is_whitespace` does not count.
fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `text` with the spaces around it removed and every run of white space inside it made one space.
#[must_use]
pub fn clean_name(text: &str) -> String {
    text.split(is_space)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// What two names are compared by: the cleaned name, case-folded, so "Figure  1" and "figure 1" are one name, and
/// "Straße" and "STRASSE" are too.
#[must_use]
pub fn name_key(text: &str) -> String {
    caseless::default_case_fold_str(&clean_name(text))
}

/// Why `text` cannot be a name, or `None` when it can. Spaces, umlauts and `#` are all fine.
#[must_use]
pub fn name_problem(text: &str) -> Option<NameProblem> {
    if text.chars().any(char::is_control) {
        return Some(NameProblem::ControlCharacter);
    }
    let cleaned = clean_name(text);
    if cleaned.is_empty() {
        return Some(NameProblem::Empty);
    }
    if cleaned.chars().count() > MAX_THING_NAME {
        return Some(NameProblem::TooLong { limit: MAX_THING_NAME });
    }
    None
}

/// The name a new thing of kind `label` gets: `"<label> <n>"` with the smallest `n` from 1 that is not taken, by
/// [`name_key`].
#[must_use]
pub fn free_name<'a>(label: &str, taken: impl IntoIterator<Item = &'a str>) -> String {
    let used = keys(taken);
    // Each taken name rules out at most one number, so one of the first `used.len() + 1` is free.
    (1..=used.len() + 1)
        .map(|number| format!("{label} {number}"))
        .find(|candidate| !used.contains(&name_key(candidate)))
        .unwrap_or_default()
}

/// `count` names for new things of kind `label`: what [`free_name`] gives, one after the other, each counting the
/// ones before it as taken. Reads `taken` once.
#[must_use]
pub fn free_names<'a>(label: &str, taken: impl IntoIterator<Item = &'a str>, count: usize) -> Vec<String> {
    let mut used = keys(taken);
    (1..=used.len() + count)
        .map(|number| format!("{label} {number}"))
        .filter(|candidate| used.insert(name_key(candidate)))
        .take(count)
        .collect()
}

/// `name` itself when nobody has it (by [`name_key`]), else the first free `"<name> (<n>)"` from 2, shortened so that
/// it fits in [`MAX_THING_NAME`]. The same state always gives the same answer.
#[must_use]
pub fn distinct_name<'a>(name: &str, taken: impl IntoIterator<Item = &'a str>) -> String {
    TakenNames::new(taken).distinct(name)
}

/// The names taken so far, for working out many names one after the other by [`distinct_name`]'s rule.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TakenNames {
    keys: HashSet<String>,
}

impl TakenNames {
    /// The names in `taken`.
    #[must_use]
    pub fn new<'a>(taken: impl IntoIterator<Item = &'a str>) -> Self {
        Self { keys: keys(taken) }
    }

    /// `name`, or the first free `"<name> (<n>)"` from 2, as [`distinct_name`] gives it.
    #[must_use]
    pub fn distinct(&self, name: &str) -> String {
        if !self.keys.contains(&name_key(name)) {
            return name.to_owned();
        }
        // The name itself is taken, and each other taken name rules out at most one number, so one of the first
        // `keys.len()` from 2 is free.
        (2..=self.keys.len() + 1)
            .map(|number| {
                let suffix = format!(" ({number})");
                let room = MAX_THING_NAME.saturating_sub(suffix.chars().count());
                let kept: String = name.chars().take(room).collect();
                clean_name(&kept) + &suffix
            })
            .find(|candidate| !self.keys.contains(&name_key(candidate)))
            .unwrap_or_default()
    }

    /// The distinct name for `name`, now taken: [`TakenNames::distinct`], then counted among the names taken.
    pub fn take(&mut self, name: &str) -> String {
        let distinct = self.distinct(name);
        self.keys.insert(name_key(&distinct));
        distinct
    }
}

fn keys<'a>(names: impl IntoIterator<Item = &'a str>) -> HashSet<String> {
    names.into_iter().map(name_key).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_kept_as_typed_but_with_the_spaces_around_and_between_words_tidied() {
        assert_eq!(clean_name("  Figure \t 1  "), "Figure 1");
    }

    #[test]
    fn white_space_is_what_python_splits_on_the_four_separators_included() {
        assert_eq!(clean_name("a\u{1c}b\u{1f}c\u{3000}d\u{85}e"), "a b c d e");
        assert_eq!(
            clean_name("a\u{200b}b"),
            "a\u{200b}b",
            "a zero-width space is no white space"
        );
    }

    #[test]
    fn two_names_that_differ_only_in_capitals_or_spaces_are_the_same_name() {
        assert_eq!(name_key("Figure  1"), name_key(" figure 1"));
        assert_eq!(name_key("Straße"), name_key("STRASSE"));
    }

    #[test]
    fn names_with_spaces_umlauts_or_a_hash_are_fine() {
        for fine in ["figure 1", "Größe der Stichprobe", "#1 priority", "Q4 (forecast)"] {
            assert_eq!(name_problem(fine), None, "{fine}");
        }
    }

    #[test]
    fn a_name_needs_some_text_and_no_control_characters() {
        assert_eq!(name_problem(""), Some(NameProblem::Empty));
        assert_eq!(name_problem("   "), Some(NameProblem::Empty));
        assert_eq!(name_problem("a\u{0}b"), Some(NameProblem::ControlCharacter));
        assert_eq!(name_problem("a\nb"), Some(NameProblem::ControlCharacter));
    }

    #[test]
    fn a_name_is_not_longer_than_the_limit_in_characters_not_bytes() {
        assert_eq!(name_problem(&"x".repeat(MAX_THING_NAME)), None);
        assert_eq!(name_problem(&"ö".repeat(MAX_THING_NAME)), None);
        assert_eq!(
            name_problem(&"x".repeat(MAX_THING_NAME + 1)),
            Some(NameProblem::TooLong { limit: MAX_THING_NAME })
        );
    }

    #[test]
    fn a_new_thing_gets_the_first_free_number_of_its_kind() {
        assert_eq!(free_name("Text box", []), "Text box 1");
        assert_eq!(free_name("Text box", ["Text box 1", "text box 2"]), "Text box 3");
        assert_eq!(free_name("Slide", ["Slide 2"]), "Slide 1");
        assert_eq!(free_name("Picture", ["Text box 1", "Slide 1"]), "Picture 1");
    }

    #[test]
    fn many_new_things_get_the_free_numbers_in_turn() {
        assert_eq!(
            free_names("Slide", ["slide 2", "Slide 4"], 3),
            ["Slide 1", "Slide 3", "Slide 5"]
        );
        assert_eq!(free_names("Slide", [], 0), Vec::<String>::new());
        assert_eq!(
            free_names("Slide", ["Slide 1"], 1),
            ["Slide 2"],
            "past every name taken"
        );
    }

    #[test]
    fn a_name_nobody_has_is_kept_and_a_taken_one_gets_a_number_from_2() {
        assert_eq!(distinct_name("Intro", ["Summary"]), "Intro");
        assert_eq!(distinct_name("Intro", ["intro"]), "Intro (2)");
        assert_eq!(distinct_name("Intro", ["intro", "Intro (2)"]), "Intro (3)");
        assert_eq!(
            distinct_name("a", ["a", "a (2)", "a (3)"]),
            "a (4)",
            "past every name taken"
        );
    }

    #[test]
    fn a_long_name_is_shortened_so_that_its_number_fits() {
        let long = "y".repeat(MAX_THING_NAME);
        let distinct = distinct_name(&long, [long.as_str()]);
        assert_eq!(distinct.chars().count(), MAX_THING_NAME);
        assert!(distinct.ends_with("y (2)"));
    }

    #[test]
    fn a_shortened_name_loses_the_space_its_cut_leaves() {
        let name = format!("{} z", "y".repeat(MAX_THING_NAME - 5));
        assert_eq!(
            distinct_name(&name, [name.as_str()]),
            format!("{} (2)", "y".repeat(MAX_THING_NAME - 5))
        );
    }

    #[test]
    fn taken_names_count_each_name_taken_for_the_next() {
        let mut taken = TakenNames::new(["Intro"]);
        assert_eq!(taken.take("Intro"), "Intro (2)");
        assert_eq!(taken.take("Intro"), "Intro (3)");
        assert_eq!(taken.distinct("Intro"), "Intro (4)");
        assert_eq!(taken.take("Other"), "Other");
        assert_eq!(taken.distinct("other"), "other (2)");
    }
}
