//! Undo and redo kept as slot splices (D3079) behave as the copies they replace: a model that keeps a copy of
//! the locked text for each unit, as sessions did before, and a session run side by side over random keystrokes, undos,
//! redos and characters left out.

use proptest::prelude::*;

use super::{Keystroke, LockedText, Session, Slot};
use crate::replication::{AllowAll, AuthorId, Branch, Dot, Key, OpeningId, Primitive, Primitives, Replica};

const ANA: OpeningId = OpeningId::from_random(0xa11a);

/// After how long without a keystroke a session unit ends, in both.
const PAUSE: u64 = 2;

/// A lock session as it was before D3079: a copy of the locked text for each undo and redo unit.
struct Model {
    text: LockedText,
    undo: Vec<LockedText>,
    redo: Vec<LockedText>,
    last: Option<(Keystroke, u64)>,
    next_local: u64,
}

impl Model {
    fn keystroke(&mut self, kind: Keystroke, ends_word: bool, time: u64) {
        let continues = self
            .last
            .is_some_and(|(last, at)| last == kind && time.saturating_sub(at) < PAUSE && !ends_word);
        if !continues {
            self.undo.push(self.text.clone());
        }
        self.redo.clear();
        self.last = Some((kind, time));
    }

    fn visible(&self) -> usize {
        self.text.slots.iter().filter(|slot| slot.is_visible()).count()
    }

    fn slot_index(&self, visible: usize) -> usize {
        self.text
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.is_visible())
            .nth(visible)
            .map_or(self.text.slots.len(), |(index, _)| index)
    }

    fn delete_slot(&mut self, index: usize) {
        match &mut self.text.slots[index] {
            Slot::New { .. } => {
                self.text.slots.remove(index);
            }
            Slot::Kept { removed, .. } => *removed = true,
        }
    }

    fn type_text(&mut self, typed: &str, time: u64) {
        for character in typed.chars() {
            self.keystroke(Keystroke::Typing, character.is_whitespace(), time);
            let index = self.slot_index(self.text.cursor);
            let local = self.next_local;
            self.next_local += 1;
            self.text.slots.insert(index, Slot::New { local, character });
            self.text.cursor += 1;
        }
    }

    fn backspace(&mut self, time: u64) -> bool {
        if self.text.cursor == 0 {
            return false;
        }
        self.keystroke(Keystroke::Deleting, false, time);
        self.text.cursor -= 1;
        self.delete_slot(self.slot_index(self.text.cursor));
        true
    }

    fn delete_forward(&mut self, time: u64) -> bool {
        if self.text.cursor >= self.visible() {
            return false;
        }
        self.keystroke(Keystroke::Deleting, false, time);
        self.delete_slot(self.slot_index(self.text.cursor));
        true
    }

    fn delete_range(&mut self, one: usize, other: usize, time: u64) {
        let (start, end) = (one.min(other), one.max(other));
        self.keystroke(Keystroke::Deleting, false, time);
        self.text.cursor = self.text.slots[..start].iter().filter(|slot| slot.is_visible()).count();
        for index in (start..=end).rev() {
            self.delete_slot(index);
        }
    }

    fn undo(&mut self) -> bool {
        let Some(before) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.text, before));
        self.last = None;
        true
    }

    fn redo(&mut self) -> bool {
        let Some(after) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.text, after));
        self.last = None;
        true
    }

    fn keep_only(&mut self, here: &impl Fn(Dot) -> bool) {
        for text in std::iter::once(&mut self.text)
            .chain(&mut self.undo)
            .chain(&mut self.redo)
        {
            text.keep_only(here);
        }
    }
}

/// One thing done to both, the time going on by `wait` before it.
#[derive(Debug, Clone)]
enum Action {
    Type {
        typed: String,
        wait: u64,
    },
    Backspace {
        wait: u64,
    },
    DeleteForward {
        wait: u64,
    },
    /// Deletes from the slot at `one` to the slot at `other`, taken modulo the number of slots.
    DeleteRange {
        one: usize,
        other: usize,
        wait: u64,
    },
    MoveTo(usize),
    Undo,
    Redo,
    /// Leaves out the kept characters whose counter's bit is set in the mask.
    KeepOnly(u8),
}

fn action() -> impl Strategy<Value = Action> {
    let wait = 0..4_u64;
    prop_oneof![
        6 => ("[ab ]{0,6}", wait.clone()).prop_map(|(typed, wait)| Action::Type { typed, wait }),
        2 => wait.clone().prop_map(|wait| Action::Backspace { wait }),
        1 => wait.clone().prop_map(|wait| Action::DeleteForward { wait }),
        1 => (0..64_usize, 0..64_usize, wait).prop_map(|(one, other, wait)| Action::DeleteRange { one, other, wait }),
        1 => (0..16_usize).prop_map(Action::MoveTo),
        3 => Just(Action::Undo),
        2 => Just(Action::Redo),
        // Mostly nothing or one character left out, so that cases go on with kept characters and units after it.
        1 => Just(Action::KeepOnly(0)),
        1 => (0..8_u32).prop_map(|bit| Action::KeepOnly(1 << bit)),
        1 => any::<u8>().prop_map(Action::KeepOnly),
    ]
}

/// A session on all of "abcdefgh", the cursor after "abcd", and its model.
fn both() -> (Session, Model) {
    let body = Key::of_document("body");
    let mut ana = Replica::new(ANA);
    let typed = Primitives(vec![Primitive::Insert {
        sequence: body.clone(),
        after: None,
        text: "abcdefgh".to_owned(),
    }]);
    ana.create(AuthorId(1), 0, typed, &AllowAll)
        .expect("an empty replica creates a document");
    let mut session = ana
        .begin_session(AuthorId(1), 0, &Branch::Main, body, 0..8, 4)
        .expect("nothing holds it");
    session.pause = PAUSE;
    let model = Model {
        text: session.locked_text.clone(),
        undo: Vec::new(),
        redo: Vec::new(),
        last: None,
        next_local: 1,
    };
    (session, model)
}

/// Does `action` at `time` to both. Returns what each said, which must agree.
fn act(session: &mut Session, model: &mut Model, action: &Action, time: u64) -> (bool, bool) {
    match action {
        Action::Type { typed, .. } => {
            session.type_text(typed, time);
            model.type_text(typed, time);
            (true, true)
        }
        Action::Backspace { .. } => (session.backspace(time), model.backspace(time)),
        Action::DeleteForward { .. } => (session.delete_forward(time), model.delete_forward(time)),
        Action::DeleteRange { one, other, .. } => {
            let count = model.text.slots.len();
            if count == 0 {
                return (true, true);
            }
            let (one, other) = (one % count, other % count);
            let name = |index: usize| model.text.slots[index].name();
            let deleted = session.delete_range(name(one), name(other), time);
            model.delete_range(one, other, time);
            (deleted, true)
        }
        Action::MoveTo(cursor) => {
            session.move_to(*cursor);
            model.text.cursor = (*cursor).min(model.visible());
            (true, true)
        }
        Action::Undo => (session.undo(), model.undo()),
        Action::Redo => (session.redo(), model.redo()),
        Action::KeepOnly(mask) => {
            let here = |dot: Dot| mask & (1 << (dot.counter % 8)) == 0;
            session.keep_only(here, session.left);
            model.keep_only(&here);
            (true, true)
        }
    }
}

proptest! {
    /// Must not break: E18.1. The key risk of keeping session units as slot splices (D3079): an undo or redo brings back
    /// another locked text or cursor than the copy it replaced did, losing typing at the end of a session.
    #[test]
    fn must_not_break_undo_kept_as_splices_brings_back_what_a_copy_did(
        actions in prop::collection::vec(action(), 1..40),
    ) {
        let (mut session, mut model) = both();
        let mut time = 0;
        for action in &actions {
            time += match action {
                Action::Type { wait, .. }
                | Action::Backspace { wait }
                | Action::DeleteForward { wait }
                | Action::DeleteRange { wait, .. } => *wait,
                _ => 0,
            };
            let (said, expected) = act(&mut session, &mut model, action, time);
            prop_assert_eq!(said, expected, "{:?}", action);
            prop_assert_eq!(&session.locked_text, &model.text, "{:?}", action);
            prop_assert_eq!((session.undo.len(), session.redo.len()), (model.undo.len(), model.redo.len()));
        }
        // Every state the undo stack holds comes back, and every one redo holds then.
        while model.undo() {
            prop_assert!(session.undo());
            prop_assert_eq!(&session.locked_text, &model.text);
        }
        prop_assert!(!session.undo());
        while model.redo() {
            prop_assert!(session.redo());
            prop_assert_eq!(&session.locked_text, &model.text);
        }
        prop_assert!(!session.redo());
    }
}

/// A unit `keep_only` left with nothing to splice stays, and brings back its cursor (Fable's trap): here a unit that only
/// deleted a kept character later left out.
#[test]
fn a_unit_left_with_nothing_to_splice_still_brings_back_its_cursor() {
    let (mut session, _) = both();
    session.move_to(8);
    assert!(session.backspace(1), "\"h\" is deleted");
    let h = Dot {
        opening: ANA,
        counter: 8,
    };
    session.keep_only(|dot| dot != h, session.left);
    assert_eq!((session.preview(), session.cursor()), ("abcdefg".to_owned(), 7));
    session.move_to(2);
    assert!(session.undo(), "the unit stays");
    assert_eq!(
        (session.preview(), session.cursor()),
        ("abcdefg".to_owned(), 7),
        "the cursor after \"g\", where it was before the delete, \"h\" left out"
    );
}
