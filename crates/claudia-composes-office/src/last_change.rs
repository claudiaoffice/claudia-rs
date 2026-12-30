//! Tracked changes, which come in as if all were accepted, and how many there were to a person.

/// What a tracked change did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChangeKind {
    PutIn,
    TookOut,
    Moved,
    NewLook,
}

/// Who made a change and when, as the file says it.
type AuthorAndDate = (Option<String>, Option<String>);

/// The change before the one at hand.
#[derive(Debug, Default)]
pub(crate) struct LastChange(Option<(ChangeKind, AuthorAndDate)>);

impl LastChange {
    /// Takes the next change, and says whether it is another one to a person. Programs cut one into many where words look
    /// different or a paragraph ends, so those that follow each other count once if they are of one kind, author and date.
    pub(crate) fn is_followed_by_another(
        &mut self,
        kind: ChangeKind,
        author: Option<String>,
        date: Option<String>,
    ) -> bool {
        // Without a date nobody can say that two belong together.
        let has_date = date.is_some();
        let change = Some((kind, (author, date)));
        let is_another = !has_date || self.0 != change;
        self.0 = change;
        is_another
    }
}
