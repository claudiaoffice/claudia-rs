//! Tracked changes, which come in as if all were accepted. The file lists them before the text, in any order, and the text has
//! their marks.

use std::collections::BTreeMap;

use claudia_odf::{ChangeInfo, ChangeMark, ChangedRegion, Deletion, OtherChange, TrackedChanges};
use claudia_office::{LossEffect, LossKind, ReadError};

use super::blocks::OdtText;
use crate::last_change::{ChangeKind, LastChange};
use crate::let_go::{LetGo, let_go};

/// The tracked changes of a text, of which each is told at its first mark.
#[derive(Debug, Default)]
pub(super) struct ChangesToTell {
    /// Those of each region of the list: one, or several that are about the same words. None once they were told.
    changes: Vec<Vec<ChangeToTell>>,
    /// By both names that a change can have.
    by_name: BTreeMap<String, usize>,
    last: LastChange,
}

#[derive(Debug)]
struct ChangeToTell {
    kind: ChangeKind,
    author: Option<String>,
    date: Option<String>,
}

impl ChangesToTell {
    /// Takes the changes with the name `name` that were not told yet, and says how many others than the last they are.
    fn tell(&mut self, name: Option<&String>) -> u32 {
        let index = name.and_then(|name| self.by_name.get(name)).copied();
        let changes = index.and_then(|index| self.changes.get_mut(index)).map(std::mem::take);
        self.count_others(changes.unwrap_or_default())
    }

    /// How many are left that no mark told of.
    pub(super) fn tell_the_rest(&mut self) -> u32 {
        let rest = self.changes.drain(..).flatten().collect();
        self.count_others(rest)
    }

    fn count_others(&mut self, changes: Vec<ChangeToTell>) -> u32 {
        changes
            .into_iter()
            .map(|change| u32::from(self.is_another(change)))
            .sum()
    }

    fn is_another(&mut self, change: ChangeToTell) -> bool {
        let ChangeToTell { kind, author, date } = change;
        self.last.is_followed_by_another(kind, author, date)
    }
}

impl OdtText<'_, '_, '_> {
    /// Takes the list of all changes. What they took out is let go here, and is nowhere else.
    pub(super) fn tracked_changes(&mut self, changes: TrackedChanges) -> Result<(), ReadError> {
        let TrackedChanges {
            is_recording,
            regions,
            unread,
        } = changes;
        let_go(LetGo::ForThePrograms, is_recording);
        self.beside(LetGo::ReportedWithTheWhole, unread)?;
        for region in regions {
            self.changed_region(region);
        }
        Ok(())
    }

    fn changed_region(&mut self, region: ChangedRegion) {
        let ChangedRegion {
            id,
            old_id,
            insertion,
            deletion,
            format_change,
            unread,
        } = region;
        // How it looked before, and who moved what where.
        let_go(LetGo::ReportedWithTheWhole, unread);
        let mut infos = Vec::new();
        for (kind, change) in [(ChangeKind::PutIn, insertion), (ChangeKind::NewLook, format_change)] {
            if let Some(OtherChange { info, unread }) = change {
                let_go(LetGo::ReportedWithTheWhole, unread);
                infos.push((kind, info));
            }
        }
        if let Some(deletion) = deletion {
            let Deletion { info, deleted, unread } = *deletion;
            let_go(LetGo::TakenOutByAChange, (deleted, unread));
            infos.push((ChangeKind::TookOut, info));
        }
        if infos.is_empty() {
            // `LibreOffice` has a name for changes it does not know itself.
            infos.push((ChangeKind::NewLook, None));
        }
        let changes = infos
            .into_iter()
            .map(|(kind, info)| self.change_of(kind, info))
            .collect();
        let to_tell = &mut self.context.changes;
        let index = to_tell.changes.len();
        let names = [id, old_id].into_iter().flatten();
        to_tell.by_name.extend(names.map(|name| (name, index)));
        to_tell.changes.push(changes);
    }

    fn change_of(&mut self, kind: ChangeKind, info: Option<ChangeInfo>) -> ChangeToTell {
        let ChangeInfo {
            creator,
            date,
            comments,
            unread,
        } = info.unwrap_or_default();
        let_go(LetGo::ReportedWithTheWhole, unread);
        // What somebody wrote about the change is a comment, and as gone as any other.
        if comments.iter().any(|comment| !comment.items.is_empty()) {
            self.draft.lose_beside(LossKind::Comment, LossEffect::Gone, 1);
        }
        ChangeToTell {
            kind,
            author: creator.and_then(|creator| creator.value),
            date: date.and_then(|date| date.value),
        }
    }

    /// Tells of the changes that `mark` belongs to, unless they were told or belong to the one before.
    pub(super) fn tell_change(&mut self, mark: &ChangeMark) {
        for _ in 0..self.context.changes.tell(mark.change.as_ref()) {
            self.draft.lose(LossKind::TrackedChange, LossEffect::Changed);
        }
    }

    /// What is unknown of a mark.
    pub(super) fn mark_beside(&mut self, mark: ChangeMark) -> Result<(), ReadError> {
        self.beside(LetGo::ReportedWithTheWhole, mark.unread)
    }
}
