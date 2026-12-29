//! Typing in a text through lock sessions (D3120, D3121): protocol 4's one typing command, lowered into keystrokes of
//! the live session, a new session, or a step of its own for an edit of a paragraph break.

use claudia_core::replication::{
    AuthorId, Branch, Dot, EndError, EndedSession, Key, LockEntry, MakeError, PARAGRAPH_BREAK, Primitives, Replica,
    Rights, Sequence, Session, SessionChar, Step,
};
use claudia_core::storage::Store;

use crate::TextAnchor;

mod branches;
mod hidden;
mod lowering;
mod session_hand_over;
mod touching;
mod undo;

/// The command `replace_text` (protocol 4, §3f), as the typing window sends it, its characters named as the live
/// session names them: delete the characters from one end of `delete` to the other, both included, then put `text`
/// right after `after`, or at the head of the text for `None` (D3122). Every edit of the cut is one: typing, Delete and
/// Backspace, Enter, and a selection deleted or typed over. The window works out which characters (D3121): Backspace
/// at a paragraph's start deletes its break; Enter at its very start puts a break after the character before that
/// break.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceTextCommand {
    /// Who types.
    pub author: AuthorId,
    /// The text typed in.
    pub sequence: Key,
    /// The character the text goes after; `None` for the head of the text.
    pub after: Option<SessionChar>,
    /// The two ends of the characters deleted first, in either order; `None` when nothing is deleted.
    pub delete: Option<(SessionChar, SessionChar)>,
    /// What is put in; a [`PARAGRAPH_BREAK`] in it starts a paragraph.
    pub text: String,
}

/// What a [`ReplaceTextCommand`] did, to be sent on by the document host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypingOutcome {
    /// The live session the command ended before it was made: its result, and which dot each of its new characters
    /// became.
    pub ended: Option<EndedSession>,
    /// The step of its own made for an edit of a paragraph break (D3121).
    pub step: Option<Step<Primitives>>,
    /// The caret after the command: the last character put in, or the character it is right after; `None` at the
    /// head of the text. Protocol 4's `cursor`.
    pub caret: Option<SessionChar>,
    /// Whether the command began a new session, whose claim, if any, is among `locks`.
    pub began: bool,
    /// The lock entries the command made, in the order made, as the store keeps them: the release of the session it
    /// ended, then the claim of the one it began. The document host sends them on, after `ended`'s step (#1088).
    pub locks: Vec<LockEntry>,
}

/// What [`TextTyping::end_session`] made: the session it ended, and the lock entries made, its release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypingEnding {
    /// The session ended, with its result and the dots its local numbers became; `None` when none was live.
    pub ended: Option<EndedSession>,
    /// The lock entries made, in the order made, as the store keeps them (#1088).
    pub locks: Vec<LockEntry>,
}

/// Why a [`ReplaceTextCommand`] was not made, and the live session it ended before, which the document host still
/// sends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypingError<E> {
    /// A step made and delivered here before the command failed, to be sent to the others: the result of the live
    /// session, made by an ending whose release or clearing failed. The session is not ended then (D3125).
    pub made: Option<Step<Primitives>>,
    /// The live session ended before the command failed. A [`TypingFailure::NotFound`] carries one only in the race of
    /// a lost claim, when the session's result is hidden behind the winner once it ended.
    pub ended: Option<EndedSession>,
    /// The lock entries made before the command failed, in the order made, as the store keeps them, to be sent on
    /// all the same (#1088): a release made before forgetting the saved session failed, a claim made before the new
    /// session could be saved, which holds until recovery.
    pub locks: Vec<LockEntry>,
    /// Why.
    pub why: TypingFailure<E>,
}

/// Why a [`ReplaceTextCommand`] was not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypingFailure<E> {
    /// It names a character the text does not hold: a local number no live session gave, or one typed and deleted
    /// again, or a dot not in the text (protocol 4's `not_found`, D3120). Nothing changed, but for the live session
    /// ended in the race of a lost claim ([`TypingError::ended`]).
    NotFound,
    /// The kernel did not make it: someone else holds a character it touches ([`MakeError::Held`], protocol 4's
    /// `locked`); it names a character its branch does not hold ([`MakeError::NotFound`], protocol 4's `not_found`),
    /// which the checks before it leave to a race, or, ending a session, to a broken invariant of the kernel
    /// (Taiga #1115); it would be over a limit of D3163 ([`MakeError::Limit`]), such as a session's result after
    /// more than 1,024 heads; or the store failed.
    Make(MakeError<E>),
}

/// A command whose characters are all named by dots, once the live session ended.
struct DotCommand<'a> {
    command: &'a ReplaceTextCommand,
    /// The character the text goes after.
    after: Option<Dot>,
    /// The two ends of the characters deleted.
    range: Option<(Dot, Dot)>,
}

impl DotCommand<'_> {
    /// The characters it names that `text` does not hold.
    fn not_in(&self, text: &Sequence<char>) -> Vec<SessionChar> {
        let range = self.range.into_iter().flat_map(|(first, last)| [first, last]);
        self.after
            .into_iter()
            .chain(range)
            .filter(|&dot| !text.contains(dot))
            .map(SessionChar::Dot)
            .collect()
    }
}

/// What a [`DotCommand`] lowered into: the step of its own, if any, and the caret.
struct Lowered {
    step: Option<Step<Primitives>>,
    caret: Option<SessionChar>,
    /// Whether a new session began.
    began: bool,
}

/// The typing of one device in one replica, through lock sessions (D3028, D3120): at most one live session, since a
/// device holds one lock and keeps one saved session (D3067). It takes [`ReplaceTextCommand`]s and lowers each into
/// keystrokes of the live session when the session holds every character it names. Otherwise it ends the live
/// session and either begins one on the words around the caret, in the caret's paragraph only, or, for an edit of a
/// paragraph break, makes one step of its own (D3121). The session is saved after every command it takes in, before
/// the command returns. Which characters a provisional id names is the document host's (D3120).
#[derive(Debug, Clone)]
pub struct TextTyping {
    branch: Branch,
    /// Whether its sessions claim what they hold: not while the device is apart (D3120).
    claims: bool,
    radius: usize,
    live: Option<Session>,
    /// Whether ending the live session failed: then it is ended before anything else, never typed into (D3125).
    ending: bool,
}

impl TextTyping {
    /// The typing on `branch`, whose sessions hold `radius` words on each side of the caret (D3028).
    #[must_use]
    pub fn new(branch: Branch, radius: usize) -> Self {
        Self {
            branch,
            claims: true,
            radius,
            live: None,
            ending: false,
        }
    }

    /// Whether its sessions claim what they hold: false while the device is apart (D3120, D3077).
    #[must_use]
    pub fn claims(&self) -> bool {
        self.claims
    }

    /// The branch it types on: once the device is apart, its offline branch, named by its first step once it has one
    /// (D3120).
    #[must_use]
    pub fn branch(&self) -> &Branch {
        &self.branch
    }

    /// The live session, if any: none while an ending that failed is unfinished, since its claim may be released and
    /// its result made, so that it has no preview to show (D3125). The next command or ending finishes it.
    #[must_use]
    pub fn live(&self) -> Option<&Session> {
        self.live.as_ref().filter(|_| !self.ending)
    }

    /// Whether the live session's claim no longer holds on its branch: it lost to another device's claim, which this
    /// replica has received since (D3062). The document host then ends the session at once (D3120, "A lost lock"). False
    /// without a live session, or for one that claimed nothing.
    #[must_use]
    pub fn claim_lost<S: Store>(&self, replica: &Replica<S>) -> bool {
        self.live().is_some_and(|live| {
            live.claim()
                .is_some_and(|claim| !replica.claims(live.branch()).iter().any(|held| held.id == claim))
        })
    }

    /// Ends the live session, if any, as [`Replica::end_session`] does. Returns what it made: the session ended, none
    /// when no session was live, and its release.
    ///
    /// # Errors
    ///
    /// When the store fails, or the session could not be ended ([`MakeError::Unstarted`]): it stays live and saved,
    /// its ending unfinished, and nothing is typed into it again; the next command or ending finishes it first. The
    /// error carries the session's result if the failed ending made it ([`TypingError::made`]), and its release if it
    /// made that ([`TypingError::locks`]).
    pub fn end_session<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<TypingEnding, Box<TypingError<S::Error>>> {
        let mark = replica.lock_mark();
        match self.end_live(replica, time, rights) {
            Ok(ended) => Ok(TypingEnding {
                ended,
                locks: replica.lock_entries_since(mark),
            }),
            Err(mut error) => {
                error.locks = replica.lock_entries_since(mark);
                Err(error)
            }
        }
    }

    /// Ends the live session, if any, as [`TextTyping::end_session`] does, the lock entries it makes left to the
    /// caller.
    fn end_live<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<Option<EndedSession>, Box<TypingError<S::Error>>> {
        let Some(session) = self.live.as_mut() else {
            return Ok(None);
        };
        match replica.end_session(session, time, rights) {
            Ok(Some(ended)) => {
                self.live = None;
                self.ending = false;
                self.started(ended.step.as_ref());
                Ok(Some(ended))
            }
            unended => Err(self.ending_failed(replica, unended_why(unended.err()))),
        }
    }

    /// The error of an ending of the live session that failed with `why`. D3125: an ending that failed, perhaps after
    /// its result was made and its claim released, is finished before anything else, and the session is never typed
    /// into again. A result made starts an offline branch all the same.
    fn ending_failed<S: Store>(
        &mut self,
        replica: &Replica<S>,
        why: MakeError<S::Error>,
    ) -> Box<TypingError<S::Error>> {
        self.ending = true;
        let made = self
            .live
            .as_ref()
            .and_then(|session| replica.made_result(session))
            .cloned();
        self.started(made.as_ref());
        Box::new(TypingError {
            ended: None,
            made,
            locks: Vec::new(),
            why: TypingFailure::Make(why),
        })
    }

    /// Makes `command` at `time`: in the live session if it holds every character named and no paragraph break is
    /// put in; else, once the live session ended, as a step of its own if it puts in or deletes a paragraph break or
    /// reaches across one, and in a new session on the words around it otherwise (D3121).
    ///
    /// # Errors
    ///
    /// [`TypingFailure::NotFound`] for a character not here, with nothing changed, or, after a lost claim hid the
    /// ended session's result, with that session; the kernel's refusal of a new claim or of the step of its own, or a
    /// store failure, with the live session ended before, if any.
    pub fn replace_text<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        command: &ReplaceTextCommand,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<TypingOutcome, Box<TypingError<S::Error>>> {
        // Every lock entry the command makes is handed out, a failure's included (#1088).
        let mark = replica.lock_mark();
        match self.replace(replica, command, time, rights) {
            Ok(mut typed) => {
                typed.locks = replica.lock_entries_since(mark);
                Ok(typed)
            }
            Err(mut error) => {
                error.locks = replica.lock_entries_since(mark);
                Err(error)
            }
        }
    }

    /// Makes `command` as [`TextTyping::replace_text`] does, the lock entries it makes left to the caller.
    fn replace<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        command: &ReplaceTextCommand,
        time: u64,
        rights: &impl Rights<Primitives>,
    ) -> Result<TypingOutcome, Box<TypingError<S::Error>>> {
        let failed = |ended, why| {
            Box::new(TypingError {
                ended,
                made: None,
                locks: Vec::new(),
                why,
            })
        };
        let checked = self.read(replica, &command.sequence, |text| {
            let missing = self.not_here(command, text);
            missing
                .is_empty()
                .then(|| (visible_after(command.after, text), dots_not_in(command, text)))
                .ok_or(missing)
        });
        let (after, not_in_text) = match checked {
            Ok(checked) => checked,
            Err(missing) => return Err(failed(None, self.refusal(replica, command, &missing))),
        };
        if let Some(typed) = self
            .type_in_live_session(replica, command, after, time)
            .map_err(|why| failed(None, why))?
        {
            return Ok(typed);
        }
        // D3125: beyond the live session only the text counts. A character the session held may be hidden by now, as
        // when a step it came from turned pending behind a claim that won over the session's (D3062).
        if !not_in_text.is_empty() {
            return Err(failed(None, self.refusal(replica, command, &not_in_text)));
        }
        let ended = self.end_live(replica, time, rights)?;
        let names = ended.as_ref().map_or(&[][..], |ended| &ended.names[..]);
        let resolved = DotCommand {
            command,
            after: command.after.map(|after| dot_of(after, names)),
            range: command
                .delete
                .map(|(first, last)| (dot_of(first, names), dot_of(last, names))),
        };
        // The result of a session whose claim lost is pending behind the winner, and hidden here too (D3120).
        let missing = self.read(replica, &command.sequence, |text| resolved.not_in(text));
        if !missing.is_empty() {
            return Err(failed(ended, self.refusal(replica, command, &missing)));
        }
        match self.lower(replica, &resolved, time, rights) {
            Ok(lowered) => Ok(TypingOutcome {
                ended,
                step: lowered.step,
                caret: lowered.caret,
                began: lowered.began,
                locks: Vec::new(),
            }),
            Err(why) => Err(failed(ended, why)),
        }
    }

    /// Reads the text `key` on the typing's branch.
    fn read<S: Store, T>(&self, replica: &mut Replica<S>, key: &Key, read: impl FnOnce(&Sequence<char>) -> T) -> T {
        let empty = Sequence::default();
        read(replica.branch(&self.branch).content().text(key).unwrap_or(&empty))
    }

    /// The characters `command` names that are not here: here is a dot in `text` or held by the live session, a local
    /// number in the live session.
    fn not_here(&self, command: &ReplaceTextCommand, text: &Sequence<char>) -> Vec<SessionChar> {
        let live = self.live.as_ref().filter(|live| *live.text() == command.sequence);
        let held = |character: SessionChar| {
            live.is_some_and(|live| {
                live.contains(character)
                    || matches!(character, SessionChar::Dot(dot) if live.before_stretch() == Some(dot))
            })
        };
        let here = |character: SessionChar| {
            held(character) || matches!(character, SessionChar::Dot(dot) if text.contains(dot))
        };
        named(command).filter(|&character| !here(character)).collect()
    }

    /// Types `command` into the live session, `after` its character made visible, if the session holds every
    /// character it names and it puts in no paragraph break; saves the session then. Returns `None` when the session
    /// does not hold the command, which then changed nothing.
    fn type_in_live_session<S: Store>(
        &mut self,
        replica: &mut Replica<S>,
        command: &ReplaceTextCommand,
        after: Option<SessionChar>,
        time: u64,
    ) -> Result<Option<TypingOutcome>, TypingFailure<S::Error>> {
        let Some(live) = self.live.as_ref().filter(|_| !self.ending) else {
            return Ok(None);
        };
        if *live.text() != command.sequence || live.author() != command.author || command.text.contains(PARAGRAPH_BREAK)
        {
            return Ok(None);
        }
        // D3125: tried on a copy, which replaces the session only when it holds everything named.
        let mut typed = live.clone();
        if !type_into(&mut typed, after, command.delete, &command.text, time) {
            return Ok(None);
        }
        replica
            .save_session(&typed)
            .map_err(|error| TypingFailure::Make(MakeError::Store(error)))?;
        let caret = typed.caret();
        self.live = Some(typed);
        Ok(Some(TypingOutcome {
            ended: None,
            step: None,
            caret,
            began: false,
            locks: Vec::new(),
        }))
    }
}

/// Why an ending of a session failed with `error`, or, for none, made nothing: the kernel ends a session on a branch
/// that keeps its heads, and does not end one whose branch lost them.
fn unended_why<E>(error: Option<EndError<E>>) -> MakeError<E> {
    match error {
        None => MakeError::Unstarted,
        Some(EndError::Store(error)) => MakeError::Store(error),
        Some(EndError::NotFound { id }) => MakeError::NotFound { id },
        Some(EndError::Limit(over)) => MakeError::Limit(over),
        Some(EndError::NotSealed(error)) => MakeError::NotSealed(error),
    }
}

/// The characters `command` names.
fn named(command: &ReplaceTextCommand) -> impl Iterator<Item = SessionChar> {
    command
        .after
        .into_iter()
        .chain(command.delete.into_iter().flat_map(|(first, last)| [first, last]))
}

/// The dots `command` names that are not in `text`.
fn dots_not_in(command: &ReplaceTextCommand, text: &Sequence<char>) -> Vec<SessionChar> {
    named(command)
        .filter(|&character| matches!(character, SessionChar::Dot(dot) if !text.contains(dot)))
        .collect()
}

/// `after` made visible in `text`: the dot of a character `text` holds deleted becomes the visible character before
/// it, or the head, so that a session, which holds visible characters only, may hold it. Others stay as they are.
fn visible_after(after: Option<SessionChar>, text: &Sequence<char>) -> Option<SessionChar> {
    let Some(SessionChar::Dot(dot)) = after else {
        return after;
    };
    match TextAnchor::After(dot)
        .offset_in(text)
        .map(|offset| TextAnchor::at(text, offset))
    {
        Some(Some(TextAnchor::After(visible))) => Some(SessionChar::Dot(visible)),
        Some(Some(TextAnchor::Start)) => None,
        Some(None) | None => after,
    }
}

/// The dot of `character`: its own, or the dot its local number became, from `names`.
#[expect(
    clippy::expect_used,
    reason = "a local number is checked to be in the live session before it ends, and the ending names each one"
)]
fn dot_of(character: SessionChar, names: &[(u64, Dot)]) -> Dot {
    match character {
        SessionChar::Dot(dot) => dot,
        SessionChar::Local(local) => names
            .iter()
            .find(|&&(number, _)| number == local)
            .map(|&(_, dot)| dot)
            .expect("the ended session names every character of its locked text"),
    }
}

/// Types into `session` at `time`: deletes `delete`, then puts `text` right after `after`. Returns false, with the
/// session changed or not, when it does not hold every character named. After a character the range deleted, the
/// text goes where the range was.
fn type_into(
    session: &mut Session,
    after: Option<SessionChar>,
    delete: Option<(SessionChar, SessionChar)>,
    text: &str,
    time: u64,
) -> bool {
    if !session.move_after(after) {
        return false;
    }
    if let Some((first, last)) = delete {
        if !session.delete_range(first, last, time) {
            return false;
        }
        // A new character the range deleted is gone, and the cursor stays where the range was.
        session.move_after(after);
    }
    session.type_text(text, time);
    true
}
