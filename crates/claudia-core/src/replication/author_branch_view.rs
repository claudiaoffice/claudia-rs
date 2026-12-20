//! A branch as one author sees it (Taiga #1117): their own steps hidden behind a claim shown where the release will put
//! them, and marked, for the windows that drew them (glossary: pending step; D3120).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::{Content, Dot, DotRange, Key, Sequence};

/// One of the author's hidden steps an [`AuthorBranchView`] shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HiddenStep {
    /// Every claim it is hidden behind, none of this replica's.
    pub claims: BTreeSet<Dot>,
    /// The dots it shows, which wait with it: those it inserts or revives, and those of the steps it brings in, as a
    /// merge does.
    pub shown: Vec<DotRange>,
}

/// The texts of a branch as one author sees them: the branch's, with the author's own steps hidden behind a claim
/// shown, save those behind a claim of this replica, which its live session shows (Taiga #1117, D3075). Everyone else's
/// hidden steps stay hidden. Text merges by ids and keeps each step's own timestamp (D3063), so the author's hidden
/// characters stand where the release puts them, on every replica that holds the same steps: a release of a claim
/// that hides only this author's steps changes no text here. Registers are not given, since a hidden set stands at a
/// timestamp known only at the release.
///
/// A character here that the branch lacks is not always the author's: a step of the author made on top of another
/// author's hidden step shows that step with it, and both wait (Taiga #1116). [`AuthorBranchView::hidden_step_of`]
/// says which of the author's steps each waits with.
#[derive(Debug, Clone)]
pub struct AuthorBranchView<'a> {
    content: Cow<'a, Content>,
    /// The author's hidden steps shown here, by id.
    hidden: BTreeMap<Dot, HiddenStep>,
}

impl<'a> AuthorBranchView<'a> {
    /// The view of `content`, the author's hidden steps `hidden` shown in it.
    pub(crate) fn new(content: Cow<'a, Content>, hidden: BTreeMap<Dot, HiddenStep>) -> Self {
        Self { content, hidden }
    }

    /// The text `key`, if a step shown here ever inserted into it.
    #[must_use]
    pub fn text(&self, key: &Key) -> Option<&Sequence<char>> {
        self.content.text(key)
    }

    /// The author's steps hidden from everyone else that are shown here, by id, with every claim each is hidden
    /// behind: the author's windows mark their characters as waiting until the release.
    #[must_use]
    pub fn hidden_steps(&self) -> &BTreeMap<Dot, HiddenStep> {
        &self.hidden
    }

    /// The author's hidden step shown here that the character `character` waits with, if any: the step that inserted
    /// it, revived it or brought it in. When two of them show it, as a hidden undo reviving what another hidden step
    /// typed, the one with the smaller id: both wait.
    #[must_use]
    pub fn hidden_step_of(&self, character: Dot) -> Option<Dot> {
        let within = |range: &DotRange| {
            range.opening == character.opening && range.first <= character.counter && character.counter <= range.last
        };
        self.hidden
            .iter()
            .find(|(_, hidden)| hidden.shown.iter().any(within))
            .map(|(&step, _)| step)
    }
}
