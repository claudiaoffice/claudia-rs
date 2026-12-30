//! The lines of the history (D3119): one for each step the author's branch shows, in the order they came to be shown
//! here.

use std::collections::BTreeSet;

use claudia_composes::StepDescription;
use claudia_core::replication::{AuthorId, Branch, Dot, Primitives, Sequence, Step};
use claudia_core::storage::Store;
use claudia_page::only_sets_page;

use super::document::Document;
use super::{DocumentHost, HostOutput};
use crate::host::{RequestToken, WindowEvent, WindowId};

/// A step's line in the history.
#[derive(Clone, PartialEq, Eq)]
pub struct HistoryLine {
    /// The step.
    pub step: Dot,
    /// The name of its author, as the document's people records have it (D3197); `None` when not known here (D3130).
    pub author_name: Option<String>,
    /// When it was made, by its author's clock, in whole seconds since 1970.
    pub time: u64,
    /// The step it reversed, if it is an undo.
    pub undoes: Option<Dot>,
    /// Whether that step is an undo itself, so that this one is a redo.
    pub redoes: bool,
    /// What it did.
    pub description: LineDescription,
}

/// What a step did, as the part of the document it changed says it (D3303).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineDescription {
    /// It changed the page.
    ChangedPage,
    /// What it did to the text, or none of the parts knows what it did.
    Text(StepDescription),
}

impl std::fmt::Debug for HistoryLine {
    /// Leaves the name out, as the description does the words, so that they reach no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HistoryLine")
            .field("step", &self.step)
            .field("time", &self.time)
            .field("undoes", &self.undoes)
            .field("redoes", &self.redoes)
            .field("description", &self.description)
            .finish_non_exhaustive()
    }
}

/// Which steps have a line, by their numbers in the history. A step hidden behind someone's claim waits for its line
/// until it is let through, as does one on a branch the author is not on until it is merged; a line once given stays.
#[derive(Debug, Default)]
pub(super) struct ListedSteps {
    /// The number of the first step not looked at yet.
    next: usize,
    /// The steps looked at that had no line then.
    waiting: BTreeSet<usize>,
    /// The steps with a line, in the order they got it.
    listed: Vec<usize>,
}

impl ListedSteps {
    /// Gives a line to each step without one that `shows` now, of a history of `steps` steps. Returns how many had one
    /// before.
    fn list(&mut self, steps: usize, shows: impl Fn(usize) -> bool) -> usize {
        let before = self.listed.len();
        self.waiting.extend(self.next..steps);
        self.next = steps;
        self.waiting.retain(|&number| {
            let waits = !shows(number);
            if !waits {
                self.listed.push(number);
            }
            waits
        });
        before
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The newest `limit` lines of the history, oldest first (protocol 4's `log`).
    pub fn history_lines(&mut self, limit: usize) -> Vec<HistoryLine> {
        let from = self.listed.listed.len().saturating_sub(limit);
        self.lines_from(from)
    }

    /// Gives each step the author's branch shows now its line, and each on main that changed the page, which is everybody's
    /// wherever they work (D3287), with nobody told. Returns how many had one before.
    pub(super) fn list_steps(&mut self) -> usize {
        let branch = self.branch().clone();
        let Document::Unlocked(signed_in) = &mut self.document else {
            return 0;
        };
        let (history, view) = signed_in.replica.history_and_branch(&branch);
        let steps = history.steps();
        self.listed.list(steps.len(), |number| {
            let step = &steps[number];
            let is_everybodys =
                branch != Branch::Main && Some(step.branch) == history.creating_step() && only_changed_page(step);
            (view.shows(number) || is_everybodys) && !history.is_refused(step.id)
        })
    }

    /// Takes the lines of steps that don't count any more off the list: they get one again when they do.
    pub(super) fn list_no_refused_steps(&mut self) {
        let Document::Unlocked(signed_in) = &self.document else {
            return;
        };
        let history = signed_in.replica.history();
        let listed = std::mem::take(&mut self.listed.listed);
        let (refused, stay) = listed
            .into_iter()
            .partition(|&number| history.is_refused(history.steps()[number].id));
        self.listed.listed = stay;
        self.listed.waiting.extend::<Vec<usize>>(refused);
    }

    /// Gives each step the author's branch shows now its line, and tells every window the new ones; `cause` is the
    /// window's request that brought them, echoed to that window only (D3011).
    pub(super) fn tell_steps_listed(&mut self, output: &mut HostOutput, cause: Option<&(WindowId, RequestToken)>) {
        let before = self.list_steps();
        if self.windows.is_empty() || self.only_looks() || before == self.listed.listed.len() {
            return;
        }
        let lines = self.lines_from(before);
        let version_vector = self.version_vector().clone();
        output.windows.extend(self.windows.iter().map(|&window| {
            let event = WindowEvent::StepsListed {
                cause: cause.filter(|(by, _)| *by == window).map(|(_, token)| token.clone()),
                version_vector: version_vector.clone(),
                lines: lines.clone(),
            };
            (window, event)
        }));
    }

    /// The lines from the number `from` on, described as they are told: what a step deleted stays in the text as
    /// tombstones, and its author may be known by now.
    fn lines_from(&mut self, from: usize) -> Vec<HistoryLine> {
        let branch = self.branch().clone();
        let Document::Unlocked(signed_in) = &mut self.document else {
            return Vec::new();
        };
        let (history, view) = signed_in.replica.history_and_branch(&branch);
        let key = claudia_composes::body_key();
        let no_text = Sequence::default();
        let text = view.content().text(&key).unwrap_or(&no_text);
        let lines: Vec<(AuthorId, HistoryLine)> = self.listed.listed[from..]
            .iter()
            .map(|&number| {
                let step = &history.steps()[number];
                let line = HistoryLine {
                    step: step.id,
                    author_name: None,
                    time: step.time,
                    undoes: step.undoes,
                    redoes: step.undoes.is_some_and(|undone| history.is_undo(undone)),
                    description: if only_changed_page(step) {
                        LineDescription::ChangedPage
                    } else {
                        LineDescription::Text(StepDescription::of(step, &key, text))
                    },
                };
                (step.author, line)
            })
            .collect();
        lines
            .into_iter()
            .map(|(author, line)| HistoryLine {
                author_name: self.author_name_of(author),
                ..line
            })
            .collect()
    }

    /// The name of `author` as it is known here: by the document's people records, which name those who are away too, else as noted
    /// when they wrote apart.
    fn author_name_of(&self, author: AuthorId) -> Option<String> {
        let named = self.name_of(author).map(str::to_owned);
        named.or_else(|| {
            let noted = self.place()?.others.iter().find(|other| other.author == Some(author))?;
            noted.author_name.clone()
        })
    }
}

/// Whether `step` changed the page and nothing else, and reversed nothing.
fn only_changed_page(step: &Step<Primitives>) -> bool {
    step.undoes.is_none() && only_sets_page(&step.payload)
}
