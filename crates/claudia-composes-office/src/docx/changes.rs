//! Tracked changes of a Word file, which come in as if all were accepted.

use claudia_docx::TrackedMark;
use claudia_office::{LossEffect, LossKind};

use super::blocks::WordText;
use crate::last_change::ChangeKind;
use crate::let_go::{LetGo, let_go};

impl WordText<'_> {
    /// Reports a tracked change, unless it belongs to the one before.
    pub(super) fn change(&mut self, kind: ChangeKind, author: Option<String>, date: Option<String>) {
        if self.context.last_change.is_followed_by_another(kind, author, date) {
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
