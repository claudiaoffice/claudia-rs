//! Presence and previews between devices, headless (Taiga #1061, D3162): someone on another device is seen like
//! someone in another window of the same device, with the name their presence carries.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::time::Duration;

use claudia_composes::TextAnchor;
use claudia_core::storage::{SealedOpening, Store};
use claudia_server::connection::wire::{Message, encode};
use claudia_server::host::{
    AttachedWindow, Have, PlaceWindow, PreviewId, RequestToken, TextEdit, Typist, WindowCharId, WindowEvent,
    WindowPlace,
};

use crate::devices::scripted::Scripted;
use crate::devices::{Device, creating_step, document};
use crate::steps::agree;

/// How long a window waits for what another device sent: far more than the 1 s the scenarios allow, so that a slow
/// machine does not fail the test, and far less than the 5 s after which presence is forgotten.
const SEEN_WITHIN: Duration = Duration::from_secs(4);

/// Two devices connected and caught up: `a` listens, `b` dials it.
async fn two_devices() -> (Device, Device) {
    let a = Device::start("ana", &[], &[]).await;
    let b = Device::start("ben", &[], &[a.address()]).await;
    agree(&[&a, &b], &[creating_step()]).await;
    (a, b)
}

/// The next `people` event of `window` whose places `wanted` accepts; fails after [`SEEN_WITHIN`].
async fn people_until(window: &mut AttachedWindow, wanted: impl Fn(&[WindowPlace]) -> bool) -> Vec<WindowPlace> {
    let waiting = async {
        loop {
            match window.next_event().await {
                Some(WindowEvent::People(places)) if wanted(&places) => return places,
                Some(_) => {}
                None => panic!("the window was let go"),
            }
        }
    };
    tokio::time::timeout(SEEN_WITHIN, waiting).await.unwrap()
}

/// The places of other devices' windows among `places`, with their author's name.
fn others(places: &[WindowPlace]) -> Vec<(Option<String>, Option<TextAnchor>)> {
    places
        .iter()
        .filter_map(|place| match &place.window {
            PlaceWindow::OtherDevice(window) => Some((window.name.clone(), place.caret)),
            PlaceWindow::Own(_) => None,
        })
        .collect()
}

/// Must not break: E18.9. The key risk of presence between devices: someone on another device is seen where their
/// caret is, with their name, and their caret goes when they leave or their device goes (D3162, D3164).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_caret_on_one_device_is_seen_on_the_other_with_its_authors_name_and_goes_with_it() {
    let (mut a, b) = two_devices().await;
    let mut bens = b.window().await;
    let anas = a.window().await;
    anas.look(None);
    let seen = people_until(&mut bens, |places| !others(places).is_empty()).await;
    assert_eq!(others(&seen), [(Some("Ana".to_owned()), Some(TextAnchor::Start))]);
    drop(anas);
    people_until(&mut bens, |places| others(places).is_empty()).await;
    let anas = a.window().await;
    anas.look(None);
    people_until(&mut bens, |places| !others(places).is_empty()).await;
    a.disconnect();
    people_until(&mut bens, |places| others(places).is_empty()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn what_someone_types_on_one_device_is_previewed_on_the_other_under_their_name() {
    let (a, b) = two_devices().await;
    let mut bens = b.window().await;
    let anas = a.window().await;
    let edit = TextEdit {
        after: None,
        remove: None,
        text: "red".to_owned(),
    };
    anas.replace_text(RequestToken("1".to_owned()), edit).await.unwrap();
    let waiting = async {
        loop {
            match bens.next_event().await {
                Some(WindowEvent::Previews(previews)) if !previews.is_empty() => return previews,
                Some(_) => {}
                None => panic!("the window was let go"),
            }
        }
    };
    let previews = tokio::time::timeout(SEEN_WITHIN, waiting).await.unwrap();
    let [preview] = previews.as_slice() else {
        panic!("one preview, not {previews:?}");
    };
    assert!(matches!(preview.id, PreviewId::Claim(_)));
    assert_eq!(preview.typist, Typist::OtherDevice(Some("Ana".to_owned())));
    assert_eq!((preview.text.as_str(), preview.caret), ("red", 3));
}

/// "Cem is typing in the same text" (E18.10): what somebody types on another device is in the file as the window shows it, and
/// they go on typing.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn what_someone_is_typing_on_another_device_is_exported_as_the_window_shows_it() {
    let (a, b) = two_devices().await;
    let (anas, cems) = (a.window().await, b.window().await);
    let typed = |after, text: &str| TextEdit {
        after,
        remove: None,
        text: text.to_owned(),
    };
    let done = cems
        .replace_text(RequestToken("1".to_owned()), typed(None, "Hurry!"))
        .await
        .unwrap();
    let shown = async {
        while anas.text_to_export().await.unwrap().paragraphs()[0].text() != "Hurry!" {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(SEEN_WITHIN, shown).await.unwrap();
    // His lock session lives: he types on at a place that only it knows.
    assert!(matches!(done.caret, Some(WindowCharId::Provisional(_))));
    let on = cems.replace_text(RequestToken("2".to_owned()), typed(done.caret, " Now."));
    assert!(on.await.is_ok());
}

/// The next `joined` or `left` event of `window`; fails after [`SEEN_WITHIN`].
async fn next_join_or_leave(window: &mut AttachedWindow) -> WindowEvent {
    let waiting = async {
        loop {
            match window.next_event().await {
                Some(event @ (WindowEvent::Joined(_) | WindowEvent::Left(_))) => return event,
                Some(_) => {}
                None => panic!("the window was let go"),
            }
        }
    };
    tokio::time::timeout(SEEN_WITHIN, waiting).await.unwrap()
}

/// "Who is here" lists someone's window on another device by the name their presence carries, and lets it go with
/// their device (D3178).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn someones_window_on_another_device_is_listed_under_their_name_until_their_device_goes() {
    let (mut a, b) = two_devices().await;
    let mut bens = b.window().await;
    let _anas = a.window().await;
    let WindowEvent::Joined(ana) = next_join_or_leave(&mut bens).await else {
        panic!("Ana's window joins first");
    };
    assert_eq!(ana.name, "Ana");
    // Each device dials the other, and the second connection may take the first one's place meanwhile: then she leaves and
    // joins again, by another number.
    let welcomed = async {
        loop {
            if let [ana] = b.window().await.welcome().peers.as_slice() {
                return ana.clone();
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let ana = tokio::time::timeout(SEEN_WITHIN, welcomed).await.unwrap();
    assert_eq!(ana.name, "Ana");
    a.disconnect();
    let left = WindowEvent::Left(ana);
    while next_join_or_leave(&mut bens).await != left {}
}

/// A connection to `device` of somebody who has no password for the document, caught up.
async fn stranger_at(device: &Device) -> Scripted {
    let mut stranger = Scripted::dial(device.address(), document()).await;
    assert!(stranger.hears_hello_for(document()).await);
    let have = stranger.people_have().await;
    stranger.send(&Message::PeopleHave(have)).await;
    stranger.send(&Message::Have(Have::default())).await;
    stranger
}

fn typed_at_the_head(text: &str) -> TextEdit {
    TextEdit {
        after: None,
        remove: None,
        text: text.to_owned(),
    }
}

/// Must not break: E18.9. The key risk of presence: whoever carries it on, or listens on a device where nobody is signed in, reads what Ana is typing
/// right now, and who is there.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_nobody_without_keys_reads_who_is_there_and_what_they_type() {
    let a = Device::start("ana", &[], &[]).await;
    let mut stranger = stranger_at(&a).await;
    let anas = a.window().await;
    anas.look(None);
    let edit = typed_at_the_head("marshland");
    anas.replace_text(RequestToken("1".to_owned()), edit).await.unwrap();
    let (mut presences, mut previews) = (0, 0);
    let listening = async {
        while presences < 2 || previews < 1 {
            let message = stranger.message().await;
            let bytes = encode(&message);
            for word in ["marsh", "Ana"] {
                assert!(
                    !bytes.windows(word.len()).any(|bytes| bytes == word.as_bytes()),
                    "{word}: {message:?}"
                );
            }
            match message {
                Message::Presence { .. } => presences += 1,
                Message::Preview { .. } => previews += 1,
                _ => {}
            }
        }
    };
    tokio::time::timeout(SEEN_WITHIN, listening).await.unwrap();
}

/// Must not break: E18.9. A device where nobody is signed in stands between two others: it passes on where Ana is and what she types, and nothing that
/// somebody else changed or made up.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_locked_device_passes_on_presence_and_nothing_forged() {
    let locked = Device::start("locked", &[], &[]).await;
    let mut stranger = stranger_at(&locked).await;
    let a = Device::start("ana", &[], &[locked.address()]).await;
    let anas = a.window().await;
    anas.look(None);
    let presence = async {
        loop {
            if let Message::Presence { opening, number, body } = stranger.message().await {
                return (opening, number, body);
            }
        }
    };
    let (opening, number, body) = tokio::time::timeout(SEEN_WITHIN, presence).await.unwrap();
    // Said once more under a later number, it would hide where she really is.
    let forged = |body: Vec<u8>| Message::Presence {
        opening,
        number: number + 1000,
        body,
    };
    stranger.send(&forged(body.clone())).await;
    let mut changed = body;
    if let Some(last) = changed.last_mut() {
        *last ^= 1;
    }
    stranger.send(&forged(changed)).await;
    stranger.send(&forged(b"Ana is here".to_vec())).await;

    let b = Device::start("ben", &[], &[locked.address()]).await;
    let mut bens = b.window().await;
    people_until(&mut bens, |places| !others(places).is_empty()).await;
    anas.replace_text(RequestToken("1".to_owned()), typed_at_the_head("red"))
        .await
        .unwrap();
    let previewed = async {
        loop {
            match bens.next_event().await {
                Some(WindowEvent::Previews(previews)) if !previews.is_empty() => return previews,
                Some(_) => {}
                None => panic!("the window was let go"),
            }
        }
    };
    let previews = tokio::time::timeout(SEEN_WITHIN, previewed).await.unwrap();
    assert_eq!(previews[0].text, "red");
    assert_eq!(previews[0].typist, Typist::OtherDevice(Some("Ana".to_owned())));
    // Who connects now is told what the locked device kept.
    drop(stranger);
    let mut listener = stranger_at(&locked).await;
    let kept = async {
        loop {
            if let Message::Presence {
                opening: of, number, ..
            } = listener.message().await
                && of == opening
            {
                return number;
            }
        }
    };
    let kept = tokio::time::timeout(SEEN_WITHIN, kept).await.unwrap();
    assert!(kept < number + 1000, "forged");
}

/// Must not break: E18.9. The key risk of a record that goes along with presence: a stranger hands it to a device as the record of Ana's opening, before she
/// writes anything. Kept there, nothing she writes would fit it, and that device would never take her text.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_the_record_of_a_presence_is_not_taken_for_the_openings() {
    let locked = Device::start("locked", &[], &[]).await;
    let mut stranger = stranger_at(&locked).await;
    let a = Device::start("ana", &[], &[locked.address()]).await;
    let anas = a.window().await;
    anas.look(None);
    let presence = async {
        loop {
            if let Message::Presence { opening, body, .. } = stranger.message().await {
                return (opening, body);
            }
        }
    };
    let (id, body) = tokio::time::timeout(SEEN_WITHIN, presence).await.unwrap();
    let (record, _) = claudia_server::sealed::split_record(&body).unwrap();
    let planted = SealedOpening {
        id,
        bytes: record.to_vec(),
    };
    stranger.send(&Message::Openings(vec![planted.clone()])).await;
    // Answered in the order sent: it was looked at.
    stranger.send(&Message::Have(Have::default())).await;
    let answered = async { while !matches!(stranger.message().await, Message::Steps(_) | Message::CaughtUp) {} };
    tokio::time::timeout(SEEN_WITHIN, answered).await.unwrap();

    anas.replace_text(RequestToken("1".to_owned()), typed_at_the_head("red"))
        .await
        .unwrap();
    anas.shown_text().await.unwrap();
    let arrives = async {
        loop {
            let store = claudia_document_file::read(&locked.file()).unwrap();
            let (Ok(steps), Ok(openings)) = (
                store.missing_from(&claudia_core::replication::VersionVector::default()),
                store.openings(),
            );
            if steps.iter().any(|step| step.id.opening == id) {
                return openings;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let openings = tokio::time::timeout(2 * SEEN_WITHIN, arrives).await.unwrap();
    assert!(openings.iter().any(|record| record.id == id) && !openings.contains(&planted));
}
