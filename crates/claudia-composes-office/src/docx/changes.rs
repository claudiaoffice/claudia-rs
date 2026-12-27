//! Tracked changes, which come in as if all were accepted, and how many there were to a person.

use claudia_docx::TrackedMark;
use claudia_office::{LossEffect, LossKind};

use super::blocks::WordText;
use crate::let_go::{LetGo, let_go};

/// What a tracked change did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChangeKind {
    PutIn,
    TookOut,
    Moved,
    NewLook,
}

/// Who made a change and when, as the file says it.
type AuthorAndDate = (Option<String>, Option<String>);

/// The change before the one at hand.
#[derive(Debug, Default)]
pub(super) struct LastChange(Option<(ChangeKind, AuthorAndDate)>);

impl WordText<'_> {
    /// Reports a tracked change. Word cuts one into many where words look different or a paragraph ends, so those that follow
    /// each other count once if they are of one kind, author and date.
    pub(super) fn change(&mut self, kind: ChangeKind, author: Option<String>, date: Option<String>) {
        // Without a date nobody can say that two belong together.
        let has_date = date.is_some();
        let change = Some((kind, (author, date)));
        if !has_date || self.context.last_change.0 != change {
            self.context.last_change.0 = change;
            self.draft.lose(LossKind::TrackedChange, LossEffect::Changed);
        }
    }

    /// Reports the change that `mark` stands for, if there is one.
    pub(super) fn marked_change(&mut self, kind: ChangeKind, mark: Option<TrackedMark>) {
        let Some(TrackedMark {
            id,
            author,
            date,
            unread,
        }) = mark
        else {
            return;
        };
        // How it looked before the change is unread in it.
        let_go(LetGo::ReportedWithTheWhole, (id, unread));
        self.change(kind, author, date);
    }
}
