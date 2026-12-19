//! A command lowered once no session is live: into a new session on the words around it, or into a step of its own
//! for an edit of a paragraph break (D3121).

use std::ops::Range;

use claudia_core::replication::{
    Dot, DotRange, MakeError, PARAGRAPH_BREAK, Primitive, Primitives, Replica, Rights, Sequence, SessionChar,
};
use claudia_core::storage::Store;

use super::{DotCommand, Lowered, ReplaceTextCommand, TextTyping, TypingFailure, type_into, visible_after};
use crate::TextAnchor;
use crate::session_stretch::session_stretch;

/// Where a command falls in its text, read before it is lowered.
struct Reach {
    /// The visible characters of the text.
    characters: Vec<char>,
    /// The caret's offset: right after `after`, or where its tombstone stands.
    caret: usize,
    /// The visible characters it deletes, as offsets.
    deleted: Range<usize>,
    /// Their dots.
    deleted_dots: Vec<Dot>,
}

impl Reach {
    /// Where the command that puts text after `after`, once the characters between the ends of `range` are deleted,
    /// falls in `text`. Every dot named is in it.
    fn of(text: &Sequence<char>, after: Option<Dot>, range: Option<(Dot, Dot)>) -> Self {
        let offset = |anchor: TextAnchor| anchor.offset_in(text).unwrap_or_default();
        let caret = offset(after.map_or(TextAnchor::Start, TextAnchor::After));
        let deleted = range.map_or(caret..caret, |(first, last)| {
            let start = |dot| text.position_of(dot).unwrap_or_default();
            start(first).min(start(last))..offset(TextAnchor::After(first)).max(offset(TextAnchor::After(last)))
        });
        Self {
            characters: text.text().chars().collect(),
            caret,
            deleted_dots: deleted.clone().filter_map(|at| text.id_at(at)).collect(),
            deleted,
        }
    }

    /// The offsets from the caret to the far end of what is deleted.
    fn hull(&self) -> Range<usize> {
        if self.deleted.is_empty() {
            return self.caret..self.caret;
        }
        self.caret.min(self.deleted.start)..self.caret.max(self.deleted.end)
    }

    /// Whether a visible paragraph break stands between the caret and the far end of what is deleted: the command
    /// deletes one, or reaches from one paragraph into another.
    fn crosses_a_break(&self) -> bool {
        self.characters[self.hull()].contains(&PARAGRAPH_BREAK)
    }
}

impl TextTyping {
    /// Lowers `resolved` once no session is live: as a step of its own when it puts in a paragraph break or reaches
    /// across one, in a new session otherwise (D3121).
    pub(super) fn lower<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        resolved: &DotCommand<'_>,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Lowered, TypingFailure<S::Error>> {
        let command = resolved.command;
        let (reach, visible_after) = self.read(replica, &command.sequence, |text| {
            let reach = Reach::of(text, resolved.after, resolved.range);
            let visible_after = match TextAnchor::at(text, reach.caret) {
                Some(TextAnchor::After(dot)) => Some(SessionChar::Dot(dot)),
                Some(TextAnchor::Start) | None => None,
            };
            (reach, visible_after)
        });
        // D3125: a caret and a range in two paragraphs make a step of their own too, rather than a refusal.
        if command.text.contains(PARAGRAPH_BREAK) || reach.crosses_a_break() {
            return self.own_step(replica, resolved, &reach.deleted_dots, time, rights);
        }
        let caret = self.type_in_new_session(replica, command, &reach, visible_after, time)?;
        Ok(Lowered {
            step: None,
            caret,
            began: true,
        })
    }

    /// Makes `resolved` as one step of its own (D3121): the delete of `deleted`, then the insert of its text after its
    /// character. It changes something: it puts in a break, or deletes the visible characters a break stands among.
    /// Returns it and the caret: the last character put in, or for a delete alone the visible character before the one
    /// named, which may be deleted.
    fn own_step<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        resolved: &DotCommand<'_>,
        deleted: &[Dot],
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Lowered, TypingFailure<S::Error>> {
        let (command, after) = (resolved.command, resolved.after);
        let mut primitives = Vec::new();
        if !deleted.is_empty() {
            primitives.push(Primitive::Delete {
                sequence: command.sequence.clone(),
                ranges: ranges_of(deleted),
            });
        }
        if !command.text.is_empty() {
            primitives.push(Primitive::Insert {
                sequence: command.sequence.clone(),
                after,
                text: command.text.clone(),
            });
        }
        let step = replica
            .make_on(command.author, time, &self.branch, Primitives(primitives), rights)
            .map_err(TypingFailure::Make)?
            .clone();
        self.started(Some(&step));
        // The insert takes the step's id and the dots after it (`Primitive::Insert`), its last character the last.
        let put_in = u64::try_from(command.text.chars().count()).unwrap_or(u64::MAX);
        let caret = match put_in.checked_sub(1) {
            // Only a delete: the character the caret is after may be gone, so answer the visible one before it.
            None => self.read(replica, &command.sequence, |text| {
                visible_after(after.map(SessionChar::Dot), text)
            }),
            Some(more) => Some(SessionChar::Dot(Dot {
                opening: step.id.opening,
                counter: step.id.counter + more,
            })),
        };
        Ok(Lowered {
            step: Some(step),
            caret,
            began: false,
        })
    }

    /// Begins a session on `radius` words around what `command` reaches, in one paragraph, and types the command into
    /// it, `after` made visible; then saves it. Returns the caret.
    fn type_in_new_session<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        command: &ReplaceTextCommand,
        reach: &Reach,
        after: Option<SessionChar>,
        time: u64,
    ) -> Result<Option<SessionChar>, TypingFailure<S::Error>> {
        let held = session_stretch(&reach.characters, reach.hull(), self.radius);
        let session = self
            .begin(
                replica,
                (command.author, time),
                command.sequence.clone(),
                held.clone(),
                reach.caret - held.start,
            )
            .map_err(TypingFailure::Make)?;
        let delete = reach
            .deleted_dots
            .first()
            .zip(reach.deleted_dots.last())
            .map(|(&first, &last)| (SessionChar::Dot(first), SessionChar::Dot(last)));
        let mut typed = session.clone();
        // The session stretch holds the caret's character and every character deleted, so the session takes the
        // command; were it not so, the session stays as it began and the command is refused rather than half typed.
        if !type_into(&mut typed, after, delete, &command.text, time) {
            self.live = Some(session);
            return Err(TypingFailure::NotFound);
        }
        if let Err(error) = replica.save_session(&typed) {
            self.live = Some(session);
            return Err(TypingFailure::Make(MakeError::Store(error)));
        }
        let caret = typed.caret();
        self.live = Some(typed);
        Ok(caret)
    }
}

/// `dots`, in the order they stand, as ranges of consecutive dots.
fn ranges_of(dots: &[Dot]) -> Vec<DotRange> {
    let mut ranges: Vec<DotRange> = Vec::new();
    for &dot in dots {
        match ranges.last_mut() {
            Some(range) if range.opening == dot.opening && range.last.checked_add(1) == Some(dot.counter) => {
                range.last = dot.counter;
            }
            _ => ranges.push(DotRange::of(dot)),
        }
    }
    ranges
}
