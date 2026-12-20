//! The device's lock sessions, as the document host drives them (D3028, D3120, D3102): one live session per device,
//! which follows the window that typed last; another window's edit is refused where it touches the held characters,
//! and takes the lock over elsewhere; the session ends at the idle time, when its window leaves or moves its caret out
//! of it, at Ctrl-Z with nothing left to undo in it, when its claim lost, and when the device goes apart; at the longest
//! time it is handed over. Every edit taken in is saved before it is answered, by `TextTyping`.

use std::collections::{BTreeMap, BTreeSet};

use claudia_composes::{ReplaceTextCommand, TextTyping, TypingEnding, TypingError, TypingFailure, TypingOutcome};
use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, EndedSession, Key, LockEntry, MakeError, Primitives, Replica, SessionChar, Step,
};
use claudia_core::storage::Store;

use super::super::{WindowEvent, WindowId};

mod host_types;
mod presence_reads;
mod provisional_id_door;

pub(super) use host_types::LiveText;
pub use host_types::{EditDone, EditRefusal, Holder, HostNow, HostOutput, MadeHere, TextEdit};
use provisional_id_door::ProvisionalIdDoor;
pub use provisional_id_door::{ProvisionalId, ProvisionalName, WindowCharId};

/// What the sessions act on: the document host's replica, the windows attached, and whether a write to its store
/// failed.
pub(super) struct HostParts<'a, S> {
    pub(super) replica: &'a mut Replica<S>,
    pub(super) windows: &'a BTreeSet<WindowId>,
    pub(super) write_failed: &'a mut bool,
}

impl<S: Store> HostParts<'_, S> {
    /// `step`, made here, for the other devices; the windows see it in the text they are shown.
    fn made_step(output: &mut HostOutput, step: Step<Primitives>) {
        output.made.push(MadeHere::Step(step));
    }

    /// `locks`, made here in this order, for the other devices: with [`HostParts::made_step`], the one path by which
    /// what this device makes leaves the sessions.
    fn made_locks(output: &mut HostOutput, locks: Vec<LockEntry>) {
        output.made.extend(locks.into_iter().map(MadeHere::Lock));
    }

    /// `event` for `window`, if it is attached.
    fn tell(&self, output: &mut HostOutput, window: Option<WindowId>, event: WindowEvent) {
        if let Some(window) = window.filter(|window| self.windows.contains(window)) {
            output.windows.push((window, event));
        }
    }
}

/// The device's typing in the text of one document host, and which window its live session belongs to.
#[derive(Debug)]
pub(super) struct Sessions {
    typing: TextTyping,
    author: AuthorId,
    /// The text typed in.
    text: Key,
    door: ProvisionalIdDoor,
    /// The window the live session belongs to: the one that typed last (D3120).
    typing_window: Option<WindowId>,
}

impl Sessions {
    /// The typing of `author` in `text`, on main, its sessions holding `radius` words on each side of the caret.
    pub(super) fn new(author: AuthorId, text: Key, radius: usize) -> Self {
        Self {
            typing: TextTyping::new(Branch::Main, radius),
            author,
            text,
            door: ProvisionalIdDoor::default(),
            typing_window: None,
        }
    }

    /// The branch the device's author types on (D3057).
    pub(super) fn branch(&self) -> &Branch {
        self.typing.branch()
    }

    /// The text `typing` names its live session, if any: the window it belongs to, which session it is, its caret, the
    /// character before its stretch, the kept characters of the stretch, visible or not, and its locked text in order,
    /// each character as the window names it (D3075, D3120).
    pub(super) fn live_text(&self) -> Option<LiveText> {
        let window = self.typing_window?;
        let live = self.typing.live()?;
        Some(LiveText {
            window,
            session: self.door.live_session(),
            cursor: live.cursor(),
            before_stretch: live.before_stretch(),
            stretch: live.stretch_ids(),
            locked_text: live
                .locked_text()
                .map(|(character, value)| (self.door.name(character), value))
                .collect(),
        })
    }

    /// Makes `edit` of `window` at `now`: its characters resolved at the provisional id door (D3120, D3103), refused with `locked` where it
    /// touches what the live session of another window holds, else taking the lock over: the other window's session
    /// ends first (D3120, "One lock per device").
    pub(super) fn replace_text<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        window: WindowId,
        edit: TextEdit,
        now: HostNow,
    ) -> (Result<EditDone, EditRefusal>, HostOutput) {
        let mut output = HostOutput::default();
        let done = self.edit(parts, &mut output, window, edit, now);
        (done, output)
    }

    fn edit<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        output: &mut HostOutput,
        window: WindowId,
        edit: TextEdit,
        now: HostNow,
    ) -> Result<EditDone, EditRefusal> {
        // A window the document host detached, as one that fell behind, may still send: it types nothing, and begins
        // no session that would outlive it. A document whose store failed takes nothing in (D3093).
        if !parts.windows.contains(&window) || *parts.write_failed {
            return Err(EditRefusal::DocumentClosing);
        }
        self.due(parts, output, now)?;
        let typing = self.typing_window == Some(window);
        let resolve = |id| self.door.resolve(window, id, typing).ok_or(EditRefusal::NotFound);
        let after = edit.after.map(resolve).transpose()?;
        let delete = match edit.remove {
            Some((first, last)) => Some((resolve(first)?, resolve(last)?)),
            None => None,
        };
        let command = ReplaceTextCommand {
            author: self.author,
            sequence: self.text.clone(),
            after,
            delete,
            text: edit.text,
        };
        if !typing && self.typing.live().is_some() {
            // An edit that names a character not here is not made, and takes no lock over.
            if !self.in_text(parts.replica, &command) {
                return Err(EditRefusal::NotFound);
            }
            if self.typing.touches_live_session(parts.replica, &command) {
                return Err(EditRefusal::Locked {
                    holder: Holder::OtherWindow,
                });
            }
            self.end(parts, output, now)?;
        }
        match self
            .typing
            .replace_text(parts.replica, &command, now.wall_seconds, &AllowAll)
        {
            Ok(outcome) => {
                // Made: the window has named these, and the names of its sessions before them are forgotten.
                let named = edit
                    .after
                    .into_iter()
                    .chain(edit.remove.into_iter().flat_map(|(first, last)| [first, last]));
                for id in named {
                    self.door.named(window, id);
                }
                Ok(EditDone {
                    caret: self.typed(parts, output, Some(window), outcome),
                })
            }
            Err(error) => Err(self.failed(parts, output, *error)),
        }
    }

    /// Whether the text holds every character `command` names by its dot, on the typing's branch.
    fn in_text<S: Store>(&self, replica: &mut Replica<S>, command: &ReplaceTextCommand) -> bool {
        let branch = self.typing.branch().clone();
        let text = replica.branch(&branch).content().text(&self.text);
        let removed = command.delete.into_iter().flat_map(|(first, last)| [first, last]);
        command
            .after
            .into_iter()
            .chain(removed)
            .all(|character| match character {
                SessionChar::Dot(dot) => text.is_some_and(|text| text.contains(dot)),
                SessionChar::Local(_) => true,
            })
    }

    /// The caret of `window` is now right after `at` (protocol 4's `look`): out of the live session it types in, the
    /// session ends (D3028), and the next keystroke claims anew. Another window's caret changes nothing here.
    pub(super) fn look<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        window: WindowId,
        at: Option<WindowCharId>,
        now: HostNow,
    ) -> HostOutput {
        let mut output = HostOutput::default();
        if self.typing_window != Some(window) || self.due(parts, &mut output, now).is_err() {
            return output;
        }
        let at = match at {
            Some(id) => match self.door.resolve(window, id, true) {
                Some(character) => {
                    self.door.named(window, id);
                    Some(character)
                }
                // Not a character here: the window's caret is unknown, and the session stays.
                None => return output,
            },
            None => None,
        };
        let inside = self.typing.live().is_some_and(|live| match at {
            Some(character) => {
                live.contains(character)
                    || matches!(character, SessionChar::Dot(dot) if live.before_stretch() == Some(dot))
            }
            None => live.before_stretch().is_none(),
        });
        if !inside {
            // A failure closes the document (D3093): nothing more to do here.
            let _ended_or_failed = self.end(parts, &mut output, now);
        }
        output
    }

    /// Ends the live session if it is `window`'s, so that what the window is shown names no provisional id (D3120).
    pub(super) fn end_for<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        window: WindowId,
        now: HostNow,
    ) -> HostOutput {
        let mut output = HostOutput::default();
        if self.typing_window == Some(window) {
            // A failure closes the document (D3093).
            let _ended_or_failed = self.end(parts, &mut output, now);
        }
        output
    }

    /// `window` has left: its session, if live, ends at once (D3120), and its ended sessions' names are forgotten.
    pub(super) fn detach<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        window: WindowId,
        now: HostNow,
    ) -> HostOutput {
        let mut output = HostOutput::default();
        if self.typing_window == Some(window) {
            // Nobody to tell the names to. A failure closes the document (D3093).
            self.typing_window = None;
            let _ended_or_failed = self.end(parts, &mut output, now);
        }
        self.door.forget(window);
        output
    }

    /// Ctrl-Z in `window`: undone inside its live session, saved; with nothing left to undo in it, the session ends.
    /// Another window's Ctrl-Z, and undoing steps of the history, are not the sessions'.
    pub(super) fn undo<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        window: WindowId,
        now: HostNow,
    ) -> HostOutput {
        let mut output = HostOutput::default();
        if self.typing_window != Some(window) || self.due(parts, &mut output, now).is_err() {
            return output;
        }
        // A session past its deadline has just ended: this Ctrl-Z undoes nothing of the sessions'.
        if self.typing_window != Some(window) {
            return output;
        }
        match self.typing.undo(parts.replica, now.wall_seconds, &AllowAll) {
            Ok(None) => {}
            Ok(Some(ending)) => self.ending(parts, &mut output, ending),
            Err(error) => {
                self.failed(parts, &mut output, *error);
            }
        }
        output
    }

    /// The time is `now`: the live session ends once idle, or is handed over at the longest time (D3028, D3120).
    pub(super) fn tick<S: Store>(&mut self, parts: &mut HostParts<'_, S>, now: HostNow) -> HostOutput {
        let mut output = HostOutput::default();
        // A failure closes the document (D3093).
        let _due_or_failed = self.due(parts, &mut output, now);
        output
    }

    /// Does what is due at `now`, before anything else a request asks, so that requests coming without a pause do not
    /// starve the timer: the live session ends once idle, or is handed over at the longest time; idle wins when both
    /// fall on the same second. A failure is said, and the document closes (D3093).
    fn due<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        output: &mut HostOutput,
        now: HostNow,
    ) -> Result<(), EditRefusal> {
        let times = parts.replica.lock_times();
        let over = |idle, longest| {
            self.typing
                .live()
                .is_some_and(|live| live.is_over(now.wall_seconds, idle, longest))
        };
        if over(times.idle, u64::MAX) {
            return self.end(parts, output, now);
        }
        if over(times.idle, times.longest) {
            match self
                .typing
                .hand_session_over(parts.replica, now.wall_seconds, &AllowAll)
            {
                Ok(outcome) => {
                    let window = self.typing_window;
                    self.typed(parts, output, window, outcome);
                }
                Err(error) => return Err(self.failed(parts, output, *error)),
            }
        }
        Ok(())
    }

    /// When the live session is to end next, idle or at the longest time; `None` when none is live.
    pub(super) fn deadline<S: Store>(&self, replica: &Replica<S>) -> Option<HostNow> {
        let times = replica.lock_times();
        self.typing.live().map(|live| HostNow {
            wall_seconds: live.deadline(times.idle, times.longest),
        })
    }

    /// Ends the live session at once if its claim lost to another device's (D3062, D3120, "A lost lock"), as this
    /// replica learns on receiving that claim, or as a claim begun or handed over finds it born lost: the window gets
    /// `named`, then `waiting` if its result is pending behind the winner.
    pub(super) fn settle<S: Store>(&mut self, parts: &mut HostParts<'_, S>, output: &mut HostOutput, now: HostNow) {
        if !self.typing.claim_lost(parts.replica) {
            return;
        }
        let window = self.typing_window;
        match self.typing.end_session(parts.replica, now.wall_seconds, &AllowAll) {
            Ok(ending) => {
                let step = ending
                    .ended
                    .as_ref()
                    .and_then(|ended| ended.step.as_ref())
                    .map(|step| step.id);
                self.ending(parts, output, ending);
                let branch = self.typing.branch().clone();
                if let Some(step) = step.filter(|&step| parts.replica.branch(&branch).pending().contains_key(&step)) {
                    parts.tell(output, window, WindowEvent::Waiting { step });
                }
            }
            Err(error) => {
                self.failed(parts, output, *error);
            }
        }
    }

    /// The device has gone apart (D3120, "Apart"): the live session is saved onto the offline branch `From(H)`, H
    /// being main's heads and this author's own steps pending on main, then ended there, its claim released on main;
    /// later sessions go on the offline branch and claim nothing. When a device counts as apart, and storing that it is
    /// with H before this (step 1 of D3120's order), are Taiga #1063's.
    pub(super) fn device_apart<S: Store>(&mut self, parts: &mut HostParts<'_, S>, now: HostNow) -> HostOutput {
        let mut output = HostOutput::default();
        // Apart already: the typing is on its offline branch, and claims nothing.
        if !self.typing.claims() {
            return output;
        }
        let offline = Branch::From(self.offline_heads(parts.replica));
        match self
            .typing
            .go_apart(parts.replica, offline, now.wall_seconds, &AllowAll)
        {
            Ok(ending) => self.ending(parts, &mut output, ending),
            Err(error) => {
                self.failed(parts, &mut output, *error);
            }
        }
        output
    }

    /// Main's heads, with the last dot of each of this author's steps pending on main, so that the offline branch
    /// shows them (D3120).
    pub(super) fn offline_heads<S: Store>(&self, replica: &mut Replica<S>) -> BTreeSet<Dot> {
        let pending: BTreeMap<_, _> = replica.main().pending();
        let mut heads = replica.main().heads().clone();
        heads.extend(
            replica
                .history()
                .steps()
                .iter()
                .filter(|step| step.author == self.author && pending.contains_key(&step.id))
                .map(Step::last),
        );
        heads
    }

    /// The document host closes: the live session ends, its claim released, so that the opening closes cleanly.
    pub(super) fn close<S: Store>(&mut self, parts: &mut HostParts<'_, S>, now: HostNow) -> HostOutput {
        self.typing_window = None;
        let mut output = HostOutput::default();
        // A failure leaves the opening on the list, for recovery (D3074).
        let _ended_or_failed = self.end(parts, &mut output, now);
        output
    }

    /// Ends the live session, if any; says why when it could not, such as a store that failed (D3093).
    fn end<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        output: &mut HostOutput,
        now: HostNow,
    ) -> Result<(), EditRefusal> {
        match self.typing.end_session(parts.replica, now.wall_seconds, &AllowAll) {
            Ok(ending) => {
                self.ending(parts, output, ending);
                Ok(())
            }
            Err(error) => Err(self.failed(parts, output, *error)),
        }
    }

    /// Takes in what ending a session made.
    fn ending<S: Store>(&mut self, parts: &HostParts<'_, S>, output: &mut HostOutput, ending: TypingEnding) {
        self.ended(parts, output, ending.ended);
        HostParts::<S>::made_locks(output, ending.locks);
    }

    /// Takes in the session `ended`, if any: its result goes out, and its window gets `named` (D3120).
    fn ended<S: Store>(&mut self, parts: &HostParts<'_, S>, output: &mut HostOutput, ended: Option<EndedSession>) {
        let Some(EndedSession { step, names }) = ended else {
            return;
        };
        if let Some(step) = step {
            HostParts::<S>::made_step(output, step);
        }
        if let Some(window) = self.typing_window.take() {
            let (session, names) = self.door.ended(window, names);
            parts.tell(output, Some(window), WindowEvent::Named { session, names });
        }
    }

    /// Takes in what `window`'s edit, or a session hand-over, made: the session it ended, the lock entries, the step of its
    /// own, and the session it began, which is `window`'s. Returns the caret as the window names it.
    fn typed<S: Store>(
        &mut self,
        parts: &HostParts<'_, S>,
        output: &mut HostOutput,
        window: Option<WindowId>,
        outcome: TypingOutcome,
    ) -> Option<WindowCharId> {
        self.ended(parts, output, outcome.ended);
        HostParts::<S>::made_locks(output, outcome.locks);
        if let Some(step) = outcome.step {
            HostParts::<S>::made_step(output, step);
        }
        if outcome.began {
            self.door.began();
        }
        self.typing_window = self.typing.live().and(window);
        outcome.caret.map(|caret| self.door.name(caret))
    }

    /// Takes in what a failed edit or ending made, and says why it failed; a failed store closes the document (D3093).
    fn failed<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        output: &mut HostOutput,
        error: TypingError<S::Error>,
    ) -> EditRefusal {
        if let Some(step) = error.made {
            HostParts::<S>::made_step(output, step);
        }
        self.ended(parts, output, error.ended);
        HostParts::<S>::made_locks(output, error.locks);
        if self.typing.live().is_none() {
            self.typing_window = None;
        }
        match error.why {
            TypingFailure::Make(MakeError::Held { claim }) => EditRefusal::Locked {
                holder: Holder::Person {
                    opening: claim.opening,
                    name: None,
                },
            },
            TypingFailure::Make(MakeError::Store(_)) => {
                *parts.write_failed = true;
                EditRefusal::DocumentClosing
            }
            // A character not here, or a document or branch with nothing to type after: nothing names it.
            TypingFailure::NotFound | TypingFailure::Make(_) => EditRefusal::NotFound,
        }
    }
}

#[cfg(test)]
mod tests;
