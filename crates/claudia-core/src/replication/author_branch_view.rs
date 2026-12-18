//! A branch as one author sees it (Taiga #1117): their own steps hidden behind a claim shown where the release will put
//! them, and marked, for the windows that drew them (glossary: pending step; D3120).

use std::borrow::Cow;
use std::collections::BTreeMap;

use super::{Content, Dot, Key, Sequence};

/// The texts of a branch as one author sees them: the branch's, with the author's own steps hidden behind a claim
/// shown, save those behind a claim of this replica, which its live session shows (Taiga #1117, D3075). Everyone else's
/// hidden steps stay hidden. Text merges by ids and keeps each step's own timestamp (D3063), so the author's hidden
/// characters stand where the release puts them, on every replica that holds the same steps: a release of a claim
/// that hides only this author's steps changes no text here. Registers are not given, since a hidden set stands at a
/// timestamp known only at the release.
///
/// A character here that the branch lacks is not always the author's: another author's step that typed after one of
/// the hidden characters is shown with them. [`AuthorBranchView::hidden_step_of`] says which are the author's.
#[derive(Debug, Clone)]
pub struct AuthorBranchView<'a> {
    content: Cow<'a, Content>,
    /// The author's hidden steps shown here, by id, with the last dot each took and the claim it is hidden behind.
    hidden: BTreeMap<Dot, (Dot, Dot)>,
}

impl<'a> AuthorBranchView<'a> {
    /// The view of `content`, the author's hidden steps `hidden` shown in it.
    pub(crate) fn new(content: Cow<'a, Content>, hidden: BTreeMap<Dot, (Dot, Dot)>) -> Self {
        Self { content, hidden }
    }

    /// The text `key`, if a step shown here ever inserted into it.
    #[must_use]
    pub fn text(&self, key: &Key) -> Option<&Sequence<char>> {
        self.content.text(key)
    }

    /// The author's steps hidden from everyone else that are shown here, by id, with the claim each is hidden
    /// behind: the author's windows mark their characters as waiting until the release.
    #[must_use]
    pub fn hidden_steps(&self) -> BTreeMap<Dot, Dot> {
        self.hidden.iter().map(|(&step, &(_, claim))| (step, claim)).collect()
    }

    /// The author's hidden step shown here that inserted the character `character`, if one did.
    #[must_use]
    pub fn hidden_step_of(&self, character: Dot) -> Option<Dot> {
        // The dots of one opening's steps do not overlap: only the last step from there before it can hold it.
        let (&step, &(last, _)) = self.hidden.range(..=character).next_back()?;
        (step.opening == character.opening && character <= last).then_some(step)
    }
}
