//! The edits of composes made at once on three replicas, each typing through its own lock sessions, and exchanged in
//! any order: after every command each device shows what a plain-string model of the command gives, and every replica
//! ends with the same text (D3040; coding standards §2, "Copies converge").

use claudia_composes::{Paragraph, ReplaceTextCommand, TextAnchor, TextTyping, TypingFailure, paragraphs};
use claudia_core::replication::{
    AllowAll, AuthorId, Branch, LockEntry, OpeningId, PARAGRAPH_BREAK, Pending, Replica, Sequence, SessionChar,
};
use proptest::prelude::*;

use super::RADIUS;
use super::failing_store::Failing;
use super::model::Shown;
use crate::common::{FIRST, HER, compose, insert, key, make, with_breaks};

/// The openings of the three devices.
const OPENINGS: [OpeningId; 3] = [
    OpeningId::from_random(0xd0),
    OpeningId::from_random(0xd1),
    OpeningId::from_random(0xd2),
];

/// One device: its replica over a store that fails when told to, its author and its typing.
#[derive(Clone)]
struct Device {
    replica: Replica<Failing>,
    author: AuthorId,
    typing: TextTyping,
    /// Every lock entry its typing handed out, in order, to be sent to the others (#1088).
    handed_out: Vec<LockEntry>,
}

/// What a device does.
#[derive(Debug, Clone)]
enum Event {
    /// Device `who` deletes up to `length` visible characters from `offset` of its text and types `text` after the
    /// character before them: typing, Backspace and Delete, Enter, and a selection across a break, typed over or not.
    Edit {
        who: usize,
        offset: usize,
        length: usize,
        text: String,
    },
    /// Device `who` types `text` right after its caret in its live session, by the caret's local number if it has one.
    AtCaret { who: usize, text: String },
    /// Device `who` presses Backspace `count` times at once in its live session: a range whose ends are named as the
    /// session names them, local numbers included.
    Backspace { who: usize, count: usize },
    /// Device `who` presses Backspace at the start of its paragraph number `paragraph`: it deletes that paragraph's
    /// break, the character before it named as the caret's.
    Join { who: usize, paragraph: usize },
    /// Device `who`'s session ends: it was idle.
    Idle { who: usize },
    /// Device `to` receives what device `from` has: its steps and lock entries, in an order `shuffle` picks.
    Sync { from: usize, to: usize, shuffle: u64 },
    /// Device `who`'s store fails from the `writes`-th write on, until it works again.
    Fail { who: usize, writes: u32 },
    /// Device `who`'s store works again.
    Work { who: usize },
}

/// The events of the property; with `failing`, stores also fail and work again.
fn event(failing: bool) -> impl Strategy<Value = Event> {
    let who = 0..3_usize;
    let failures = u32::from(failing);
    prop_oneof![
        6 => (who.clone(), any::<usize>(), 0..4_usize, "[ab ¶]{0,3}")
            .prop_map(|(who, offset, length, text)| Event::Edit { who, offset, length, text }),
        4 => (who.clone(), "[ab ]{1,3}").prop_map(|(who, text)| Event::AtCaret { who, text }),
        2 => (who.clone(), 1..4_usize).prop_map(|(who, count)| Event::Backspace { who, count }),
        1 => (who.clone(), 1..4_usize).prop_map(|(who, paragraph)| Event::Join { who, paragraph }),
        2 => who.clone().prop_map(|who| Event::Idle { who }),
        3 => (who.clone(), who.clone(), any::<u64>()).prop_map(|(from, to, shuffle)| Event::Sync { from, to, shuffle }),
        2 * failures => (who.clone(), 0..4_u32).prop_map(|(who, writes)| Event::Fail { who, writes }),
        2 * failures => who.prop_map(|who| Event::Work { who }),
    ]
}

/// Three devices, each a new replica of Ana's compose "¶ab¶ab".
#[expect(
    clippy::expect_used,
    reason = "a test helper: an empty store opens, and one that works keeps the steps"
)]
fn devices() -> Vec<Device> {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "ab¶ab")]);
    OPENINGS
        .into_iter()
        .zip(1..)
        .map(|(opening, author)| {
            let mut replica = Replica::open(opening, Failing::default(), &AllowAll).expect("an empty store opens");
            for step in ana.history().steps().to_vec() {
                replica.receive(step, &AllowAll).expect("the store works");
            }
            Device {
                replica,
                author: AuthorId(author),
                typing: TextTyping::new(Branch::Main, RADIUS),
                handed_out: Vec::new(),
            }
        })
        .collect()
}

/// The device's text, as its replica holds it.
fn text_of(replica: &Replica<Failing>) -> Sequence<char> {
    replica.content().text(&key()).cloned().unwrap_or_default()
}

/// What `replica` holds, with `¶` written for a paragraph break.
fn written(replica: &Replica<Failing>) -> String {
    text_of(replica).text().replace(PARAGRAPH_BREAK, "¶")
}

/// The anchor at `offset` of `text`, as a session names it.
fn after(text: &Sequence<char>, offset: usize) -> Option<SessionChar> {
    match TextAnchor::at(text, offset) {
        Some(TextAnchor::After(dot)) => Some(SessionChar::Dot(dot)),
        Some(TextAnchor::Start) | None => None,
    }
}

/// The command `event` stands for on `device`; `None` when it has nothing to do.
fn command(device: &Device, event: &Event) -> Option<ReplaceTextCommand> {
    let text = text_of(&device.replica);
    let (after, delete, typed) = match event {
        Event::Edit {
            offset,
            length,
            text: typed,
            ..
        } => {
            let offset = offset % (text.len() + 1);
            let last = (offset + length).min(text.len());
            let delete = (offset < last).then(|| {
                let id = |at| SessionChar::Dot(text.id_at(at).unwrap_or_else(|| unreachable!("a visible character")));
                (id(offset), id(last - 1))
            });
            (after(&text, offset), delete, with_breaks(typed))
        }
        Event::AtCaret { text: typed, .. } => (device.typing.live()?.caret(), None, typed.clone()),
        Event::Backspace { count, .. } => {
            let live = device.typing.live()?;
            let cursor = live.cursor();
            // At the start of the session stretch there is nothing of the session's to delete.
            let count = (*count).min(cursor);
            if count == 0 {
                return None;
            }
            let mut probe = live.clone();
            probe.move_to(cursor.checked_sub(count)?);
            let caret = probe.caret();
            probe.move_to(cursor - count + 1);
            (caret, Some((probe.caret()?, live.caret()?)), String::new())
        }
        Event::Join { paragraph, .. } => {
            let id = paragraphs(&text).get(*paragraph).map(|Paragraph { id, .. }| *id)?;
            let at = text.position_of(id)?;
            let joined = SessionChar::Dot(id);
            (after(&text, at), Some((joined, joined)), String::new())
        }
        Event::Idle { .. } | Event::Sync { .. } | Event::Fail { .. } | Event::Work { .. } => return None,
    };
    Some(ReplaceTextCommand {
        author: device.author,
        sequence: key(),
        after,
        delete,
        text: typed,
    })
}

/// The live session whose preview `device` shows.
fn previewed(device: &Device) -> Option<&claudia_core::replication::Session> {
    device.typing.live()
}

/// What `device` shows: its text with its live session's preview spliced in; `None` while a claim that won hides
/// characters the session holds.
fn shown(device: &Device, text: &Sequence<char>) -> Option<String> {
    Shown::of(text, previewed(device)).map(|shown| shown.characters.into_iter().collect())
}

/// Plays `command` on `device` at `time`, and checks that it shows what the model gives: the command applied by
/// offsets to what was shown, when it was made, or what was shown, when it was refused. A command that ended the live
/// session is modelled on what was shown once the session ended, which a copy of the device ends alike: the release
/// may show steps that were pending behind it. One refused after it wrote a step or a lock entry, or that left an
/// ending unfinished, is not modelled.
fn type_on(device: &mut Device, command: &ReplaceTextCommand, time: u64) {
    let mut copy = device.clone();
    let written_before = (
        device.replica.history().steps().len(),
        device.replica.lock_entries().len(),
    );
    // A claim that won may hide a step the live session holds characters of: then a command naming them may not be
    // found.
    let hidden = Shown::of(&text_of(&device.replica), previewed(device)).is_none();
    let was_live = device.typing.live().is_some();
    let made = device
        .typing
        .replace_text(&mut device.replica, command, time, &AllowAll);
    device.handed_out.extend(match &made {
        Ok(typed) => typed.locks.clone(),
        Err(error) => error.locks.clone(),
    });
    // Refused where someone else holds a part it touches, or the store failed: the next event goes on. Never for a
    // character the device shows, but in the race of a lost claim (D3125): a claim that won hides characters the
    // session held, or, once the session ended, its result.
    let ended = match &made {
        Ok(typed) => typed.ended.is_some(),
        Err(error) => {
            let race = hidden || error.ended.is_some();
            assert!(
                error.why != TypingFailure::NotFound || race,
                "{command:?} names what the device shows"
            );
            error.ended.is_some()
        }
    };
    let command = if ended {
        ended_alike(&mut copy, command, time)
    } else {
        command.clone()
    };
    let before = text_of(&copy.replica);
    let modelled = Shown::of(&before, previewed(&copy))
        .map(|shown| (shown.after(&command), shown.characters.iter().collect::<String>()));
    // A failed ending may have made its result and its release, which shows the steps pending behind its claim: no
    // model of what is shown then, but the property's end checks it all the same.
    let wrote = (
        device.replica.history().steps().len(),
        device.replica.lock_entries().len(),
    ) != written_before;
    // An ending left unfinished shows no session, its typing not in the text yet: the window draws its own (D3120).
    let unfinished = made.is_err() && !ended && was_live && device.typing.live().is_none();
    let modelled = modelled.filter(|_| made.is_ok() || ended || !(wrote || unfinished));
    let now = text_of(&device.replica);
    if let (Some((Some(changed), unchanged)), Some(shown)) = (modelled, shown(device, &now)) {
        let expected = if made.is_ok() { changed } else { unchanged };
        assert_eq!(shown, expected, "{command:?} on {:?}", before.text());
    }
    let preview = device.typing.live().map(claudia_core::replication::Session::preview);
    assert!(
        !preview.is_some_and(|preview| preview.contains(PARAGRAPH_BREAK)),
        "a session never holds a paragraph break (D3121)"
    );
}

/// Ends `copy`'s live session as the command did on the device, and returns the command with its local numbers named
/// by the dots they became.
#[expect(
    clippy::expect_used,
    reason = "a test helper: the copy ends as the device did, its store in the same state"
)]
fn ended_alike(copy: &mut Device, command: &ReplaceTextCommand, time: u64) -> ReplaceTextCommand {
    let ended = copy
        .typing
        .end_session(&mut copy.replica, time, &AllowAll)
        .expect("the copy ends as the device did")
        .ended
        .expect("a session was live");
    let dot = |character: SessionChar| match character {
        SessionChar::Local(local) => {
            let named = ended.names.iter().find(|&&(number, _)| number == local);
            SessionChar::Dot(named.expect("every local number named is named at the end").1)
        }
        SessionChar::Dot(_) => character,
    };
    ReplaceTextCommand {
        after: command.after.map(dot),
        delete: command.delete.map(|(first, last)| (dot(first), dot(last))),
        ..command.clone()
    }
}

/// Ends `device`'s live session at `time`, if any; with a failing store, the ending is finished later.
fn idle(device: &mut Device, time: u64) {
    let ending = device.typing.end_session(&mut device.replica, time, &AllowAll);
    device.handed_out.extend(match ending {
        Ok(ending) => ending.locks,
        Err(error) => error.locks,
    });
}

/// Plays `event` at `time` on the devices.
fn play(devices: &mut [Device], event: &Event, time: u64) {
    match *event {
        Event::Idle { who } => idle(&mut devices[who], time),
        Event::Sync { from, to, shuffle } => sync(devices, from, to, shuffle),
        Event::Fail { who, writes } => devices[who].replica.store().succeeding.set(Some(writes)),
        Event::Work { who } => devices[who].replica.store().succeeding.set(None),
        Event::Edit { who, .. }
        | Event::AtCaret { who, .. }
        | Event::Backspace { who, .. }
        | Event::Join { who, .. } => {
            let device = &mut devices[who];
            if let Some(command) = command(device, event) {
                type_on(device, &command, time);
            }
        }
    }
}

/// Device `to` receives every step and lock entry of device `from`, in an order `shuffle` picks. What its store
/// fails to keep waits, and comes again with the next sync.
fn sync(devices: &mut [Device], from: usize, to: usize, shuffle: u64) {
    if from == to {
        return;
    }
    let steps = devices[from].replica.history().steps().to_vec();
    let mut locks: Vec<_> = devices[from].replica.lock_entries().into_iter().cloned().collect();
    let key = |index: usize| (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ shuffle;
    let mut order: Vec<usize> = (0..steps.len()).collect();
    order.sort_by_key(|&index| key(index));
    let receiver = &mut devices[to].replica;
    for index in order {
        let _waits = receiver.receive(steps[index].clone(), &AllowAll);
    }
    locks.sort_by_key(|entry| entry.id.counter ^ shuffle);
    for entry in locks {
        let _waits = receiver.receive_lock(entry);
    }
}

/// Plays `events`, then every store works, every session ends and all meet; checks that they converged.
fn converge(events: &[Event]) -> Result<(), TestCaseError> {
    let mut devices = devices();
    for (time, event) in (1..).zip(events) {
        play(&mut devices, event, time);
    }
    for device in &mut devices {
        device.replica.store().succeeding.set(None);
        let ended = device.typing.end_session(&mut device.replica, 1000, &AllowAll);
        prop_assert!(ended.is_ok(), "a session ends once the store works");
        device
            .handed_out
            .extend(ended.map_or_else(|_| Vec::new(), |ending| ending.locks));
        // A claim made before the saved session failed is released by recovering, as after a restart (#1044).
        let opening = device.replica.history().opening();
        let recovered = device.replica.recover(&[opening], 1000, &AllowAll);
        prop_assert!(recovered.is_ok());
        device
            .handed_out
            .extend(recovered.map_or_else(|_| Vec::new(), |recovered| recovered.releases));
        // #1088: every lock entry of its own the device holds was handed out, once and in order.
        let own: Vec<LockEntry> = device
            .replica
            .lock_entries()
            .into_iter()
            .filter(|entry| entry.id.opening == opening)
            .cloned()
            .collect();
        prop_assert_eq!(&device.handed_out, &own);
    }
    for _ in 0..2 {
        for from in 0..3 {
            for to in 0..3 {
                sync(&mut devices, from, to, 0);
            }
        }
    }
    let first = &devices[0].replica;
    for device in &devices[1..] {
        prop_assert_eq!(written(&device.replica), written(first));
        prop_assert_eq!(paragraphs(&text_of(&device.replica)), paragraphs(&text_of(first)));
        prop_assert_eq!(device.replica.main().pending(), first.main().pending());
    }
    for device in &devices {
        let pending = device.replica.main().pending();
        let hidden = pending
            .values()
            .filter(|pending| matches!(pending, Pending::Hidden { .. }));
        prop_assert_eq!(hidden.count(), 0, "every claim is released");
        prop_assert!(device.replica.claims(&Branch::Main).is_empty());
    }
    Ok(())
}

proptest! {
    /// Must not break: E18.3. The key risk of editing text: replicas that diverge, or a device that shows other than
    /// what was typed. Three devices type, delete, press Backspace by local numbers, Enter and Backspace at a
    /// paragraph's start, and delete selections across breaks at once, each through its own lock sessions, some edits
    /// refused where another holds the words; they pass on their steps and lock entries in any order. After every
    /// command a device shows what a plain-string model of it gives. Once every session ended and all met, every
    /// replica shows the same text and paragraphs and the same pending steps, and none is hidden behind a lock.
    #[test]
    fn must_not_break_devices_that_edit_a_text_at_once_end_with_the_same_text(
        events in proptest::collection::vec(event(false), 0..40),
    ) {
        converge(&events)?;
    }

    /// The same with stores that fail and work again: a keystroke, a claim or an ending that cannot be stored changes
    /// nothing shown, and an ending that failed is finished later, its result made once.
    #[test]
    fn devices_whose_stores_fail_at_times_still_end_with_the_same_text(
        events in proptest::collection::vec(event(true), 0..40),
    ) {
        converge(&events)?;
    }
}

#[test]
fn the_devices_start_from_one_text() {
    let devices = devices();
    assert_eq!(written(&devices[2].replica), "¶ab¶ab");
    assert_eq!(devices[1].replica.history().opening(), OPENINGS[1]);
}
