//! The edits of composes made at once on three replicas, each typing through its own lock sessions, and exchanged in
//! any order: every replica ends with the same text (D3040; coding standards §2, "Copies converge").

use claudia_composes::{Anchor, Paragraph, ReplaceTextCommand, TextTyping, TypingFailure, paragraphs};
use claudia_core::replication::{
    AllowAll, AuthorId, Branch, OpeningId, PARAGRAPH_BREAK, Pending, Replica, Sequence, SessionChar,
};
use proptest::prelude::*;

use super::{RADIUS, shown};
use crate::common::{ANA, BEN, body, compose, insert, key, make, with_breaks};

const CARL: OpeningId = OpeningId::from_random(0xca11);

/// One device: its replica, its author and its typing.
struct Device {
    replica: Replica,
    author: AuthorId,
    typing: TextTyping,
}

/// What a device does.
#[derive(Debug, Clone)]
enum Event {
    /// Device `who` deletes up to `length` visible characters from `offset` of what it shows and types `text` after
    /// the character before them: typing, Backspace and Delete, Enter, and a selection across a break, typed over or
    /// not.
    Edit {
        who: usize,
        offset: usize,
        length: usize,
        text: String,
    },
    /// Device `who` types `text` right after its caret in its live session, by the caret's local number if it has one.
    AtCaret { who: usize, text: String },
    /// Device `who` presses Backspace at the start of its paragraph number `paragraph`: it deletes that paragraph's
    /// break, the character before it named as the caret's.
    Join { who: usize, paragraph: usize },
    /// Device `who`'s session ends: it was idle.
    Idle { who: usize },
    /// Device `to` receives what device `from` has: its steps and lock entries, in an order `shuffle` picks.
    Sync { from: usize, to: usize, shuffle: u64 },
}

fn event() -> impl Strategy<Value = Event> {
    let who = 0..3_usize;
    prop_oneof![
        6 => (who.clone(), any::<usize>(), 0..4_usize, "[ab ¶]{0,3}")
            .prop_map(|(who, offset, length, text)| Event::Edit { who, offset, length, text }),
        4 => (who.clone(), "[ab ]{1,3}").prop_map(|(who, text)| Event::AtCaret { who, text }),
        1 => (who.clone(), 1..4_usize).prop_map(|(who, paragraph)| Event::Join { who, paragraph }),
        2 => who.clone().prop_map(|who| Event::Idle { who }),
        3 => (who.clone(), who, any::<u64>()).prop_map(|(from, to, shuffle)| Event::Sync { from, to, shuffle }),
    ]
}

/// Three devices with Ana's compose "¶ab¶ab".
fn devices() -> Vec<Device> {
    let (mut ana, mut ben) = compose();
    make(
        &mut ana,
        crate::common::HER,
        vec![insert(Some(crate::common::FIRST), "ab¶ab")],
    );
    crate::common::exchange(&mut ana, &mut ben);
    let mut carl = Replica::new(CARL);
    for step in ana.history().steps().to_vec() {
        let Ok(_) = carl.receive(step, &AllowAll);
    }
    [ana, ben, carl]
        .into_iter()
        .zip(1..)
        .map(|(replica, author)| Device {
            replica,
            author: AuthorId(author),
            typing: TextTyping::new(Branch::Main, RADIUS),
        })
        .collect()
}

/// The anchor at `offset` of `text`, as a session names it.
fn after(text: &Sequence<char>, offset: usize) -> Option<SessionChar> {
    match Anchor::at(text, offset) {
        Some(Anchor::After(dot)) => Some(SessionChar::Dot(dot)),
        Some(Anchor::Head) | None => None,
    }
}

/// The command `event` stands for on `device`, from what it shows; `None` when it has nothing to do.
fn command(device: &Device, event: &Event) -> Option<ReplaceTextCommand> {
    let text = body(&device.replica);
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
        Event::Join { paragraph, .. } => {
            let id = paragraphs(&text).get(*paragraph).map(|Paragraph { id, .. }| *id)?;
            let at = text.position_of(id)?;
            (
                after(&text, at),
                Some((SessionChar::Dot(id), SessionChar::Dot(id))),
                String::new(),
            )
        }
        Event::Idle { .. } | Event::Sync { .. } => return None,
    };
    Some(ReplaceTextCommand {
        author: device.author,
        sequence: key(),
        after,
        delete,
        text: typed,
    })
}

/// Ends `device`'s live session at `time`, if any.
#[expect(
    clippy::expect_used,
    reason = "a test helper: a session on main keeps its heads, and the store in memory never fails"
)]
fn end(device: &mut Device, time: u64) {
    device
        .typing
        .end_session(&mut device.replica, time, &AllowAll)
        .expect("the session ends");
}

/// Plays `event` at `time` on the devices.
fn play(devices: &mut [Device], event: &Event, time: u64) {
    match *event {
        Event::Idle { who } => {
            end(&mut devices[who], time);
        }
        Event::Sync { from, to, shuffle } => sync(devices, from, to, shuffle),
        Event::Edit { who, .. } | Event::AtCaret { who, .. } | Event::Join { who, .. } => {
            let device = &mut devices[who];
            let Some(command) = command(device, event) else {
                return;
            };
            // Refused where someone else holds a part it touches: the next event goes on. Never for a character the
            // device does not show.
            if let Err(error) = device
                .typing
                .replace_text(&mut device.replica, &command, time, &AllowAll)
            {
                assert_ne!(
                    error.why,
                    TypingFailure::NotFound,
                    "{command:?} names what the device shows"
                );
            }
            let preview = device.typing.live().map(claudia_core::replication::Session::preview);
            assert!(
                !preview.is_some_and(|preview| preview.contains(PARAGRAPH_BREAK)),
                "a session never holds a paragraph break (D3121)"
            );
        }
    }
}

/// Device `to` receives every step and lock entry of device `from`, in an order `shuffle` picks.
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
        let Ok(_) = receiver.receive(steps[index].clone(), &AllowAll);
    }
    locks.sort_by_key(|entry| entry.id.counter ^ shuffle);
    for entry in locks {
        let Ok(_) = receiver.receive_lock(entry);
    }
}

proptest! {
    /// Must not break: E18.3. The key risk of editing text: replicas that diverge. Three devices type, delete, press
    /// Enter and Backspace at a paragraph's start, and delete selections across breaks at once, each through its own
    /// lock sessions, some edits refused where another holds the words; they pass on their steps and lock entries in
    /// any order. Once every session ended and all met, every replica shows the same text and paragraphs and the same
    /// pending steps, and none is hidden behind a lock any more.
    #[test]
    fn must_not_break_devices_that_edit_a_text_at_once_end_with_the_same_text(
        events in proptest::collection::vec(event(), 0..40),
    ) {
        let mut devices = devices();
        for (time, event) in (1..).zip(&events) {
            play(&mut devices, event, time);
        }
        for device in &mut devices {
            end(device, 1000);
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
            prop_assert_eq!(shown(&device.replica), shown(first));
            prop_assert_eq!(paragraphs(&body(&device.replica)), paragraphs(&body(first)));
            prop_assert_eq!(device.replica.main().pending(), first.main().pending());
        }
        for device in &devices {
            let hidden = device.replica.main().pending().into_values().filter(|pending| matches!(pending, Pending::Hidden { .. }));
            prop_assert_eq!(hidden.count(), 0, "every claim is released");
            prop_assert!(device.replica.claims(&Branch::Main).is_empty());
        }
    }
}

#[test]
fn the_devices_start_from_one_text() {
    let devices = devices();
    assert_eq!(shown(&devices[2].replica), "¶ab¶ab");
    assert_eq!(devices[0].replica.history().opening(), ANA);
    assert_eq!(devices[1].replica.history().opening(), BEN);
}
