//! Inviting with a one-time code between devices, headless (Taiga #1214, D3195; the scenarios of "I invite someone with a
//! one-time code" and "What someone may do is what I chose" in `doc/specs/e18-14/sharing.feature`). Ana's laptop is `a`.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::time::Duration;

use claudia_core::people::{InvitationState, Role, WhyOut};
use claudia_core::storage::Store;
use claudia_exchange::{PageMargins, PageOrientation, PageSetup};
use claudia_server::connection::wire::Message;
use claudia_server::host::{
    AttachedWindow, EditRefusal, Have, Invitee, ListedPerson, PeopleBytes, PlaceWindow, RequestToken, ShownText,
    TextEdit, WindowCharId, WindowEvent, WindowGone, WindowPlace,
};
use claudia_server::{Error, UserName};

use crate::devices::scripted::Scripted;
use crate::devices::{Author, Device, document};
use crate::signed_in::PASSWORD;

/// How long a test waits for devices to agree before it fails, so that a broken build fails rather than hangs.
const WITHIN: Duration = Duration::from_secs(20);

/// The password Ben chooses.
const BENS: &str = "Garden-2028";

fn ben(role: Role) -> Invitee {
    Invitee::New {
        name: "Ben".to_owned(),
        role,
    }
}

/// The code Ana gets for `invitee` in her window, as she is shown it.
async fn code_for(ana: &Device, window: &AttachedWindow, invitee: Invitee) -> String {
    let code = ana.documents().invite(window.people_requests(), invitee).await;
    code.unwrap().shown().to_string()
}

/// Ben's window on `device`, which he opens with `code`, choosing his password. The code comes to his device in its own time.
async fn comes_in(device: &Device, code: &str) -> Result<AttachedWindow, Error> {
    comes_in_as("ben", device, code).await
}

/// As [`comes_in`], for who is called `name`.
async fn comes_in_as(name: &str, device: &Device, code: &str) -> Result<AttachedWindow, Error> {
    let coming = async {
        loop {
            match device.documents().open_with_code(document(), name, code, BENS).await {
                Err(Error::CodeWrong) => tokio::time::sleep(Duration::from_millis(20)).await,
                came => return came,
            }
        }
    };
    tokio::time::timeout(WITHIN, coming).await.unwrap()
}

/// Ben's window on `device`, which he opens with his password.
async fn opens(device: &Device) -> Result<AttachedWindow, Error> {
    device.documents().open_as(document(), "Ben", BENS).await
}

/// The text `window` shows.
async fn text(window: &AttachedWindow) -> String {
    let ShownText { paragraphs } = window.shown_text().await.unwrap();
    let chunks = paragraphs.into_iter().flat_map(|paragraph| paragraph.chunks);
    chunks.map(|chunk| chunk.text).collect()
}

/// `window` types `typed` at the head of the first paragraph, once nobody else holds it: what somebody typed comes in a
/// message before the one that lets go of its place. No lock ends by itself in these tests, so one never let go of fails them.
async fn types(window: &AttachedWindow, typed: &str) -> Result<(), EditRefusal> {
    let typing = async {
        loop {
            let edit = TextEdit {
                after: Some(WindowCharId::Real(document().creating_step())),
                remove: None,
                text: typed.to_owned(),
            };
            let done = window.replace_text(RequestToken("1".to_owned()), edit).await;
            // Reading the text ends the lock session, so that what was typed is a step.
            text(window).await;
            match done {
                Err(EditRefusal::Locked { .. }) => tokio::time::sleep(Duration::from_millis(20)).await,
                done => return done.map(|_| ()),
            }
        }
    };
    tokio::time::timeout(WITHIN, typing).await.unwrap()
}

/// Completes once `window` shows `wanted`.
async fn reads(window: &AttachedWindow, wanted: &str) {
    let reading = async {
        while text(window).await != wanted {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let read = tokio::time::timeout(WITHIN, reading).await;
    assert!(read.is_ok(), "{:?}, not {wanted:?}", text(window).await);
}

/// Completes once `window` exports `wanted` (E18.10): whoever can read a text can export it. While somebody's words and what their preview shows cross on
/// the way, both can be in it for a moment.
async fn exports(window: &AttachedWindow, wanted: &str) {
    let exporting = async {
        loop {
            let text = window.text_to_export().await.unwrap();
            if text.paragraphs()[0].text() == wanted {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let exported = tokio::time::timeout(WITHIN, exporting).await;
    assert!(exported.is_ok(), "not {wanted:?}");
}

/// Completes once the Share window over `window` lists Ana, then `others`.
async fn lists(window: &AttachedWindow, others: &[ListedPerson]) {
    let ana = person("Ana", Role::Owner, None);
    let wanted = [&[ana], others].concat();
    let waiting = async {
        while window.listed_people().await.unwrap() != wanted {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let listed = tokio::time::timeout(WITHIN, waiting).await;
    assert!(listed.is_ok(), "{:?}, not {wanted:?}", window.listed_people().await);
}

fn person(name: &str, role: Role, invited: Option<InvitationState>) -> ListedPerson {
    ListedPerson {
        name: name.to_owned(),
        role,
        invited,
        code_tried_again: false,
    }
}

/// Why who has `window` is out, once they are told.
async fn told_out(window: &mut AttachedWindow) -> WhyOut {
    let waiting = async {
        loop {
            if let WindowEvent::Out(why) = window.next_event().await.unwrap() {
                return why;
            }
        }
    };
    tokio::time::timeout(WITHIN, waiting).await.unwrap()
}

/// Must not break: E18.14. The key risk of inviting: Ben can't come in with his code, can't come back with his password, or
/// what he writes never reaches Ana.
#[tokio::test]
async fn must_not_break_ben_comes_in_with_his_code_and_chooses_his_own_password() {
    let a = Device::start("a", &[], &[]).await;
    let anas = a.window().await;
    types(&anas, "Hello world").await.unwrap();
    let code = code_for(&a, &anas, ben(Role::Editor)).await;
    lists(&anas, &[person("Ben", Role::Editor, Some(InvitationState::Open))]).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let bens = comes_in(&b, &code).await.unwrap();
    assert_eq!(
        (bens.welcome().author_name.as_str(), bens.welcome().role),
        ("Ben", Role::Editor)
    );
    reads(&bens, "Hello world").await;
    lists(&anas, &[person("Ben", Role::Editor, None)]).await;
    types(&bens, "Hello Ana. ").await.unwrap();
    reads(&anas, "Hello Ana. Hello world").await;
    types(&anas, "Hello Ben. ").await.unwrap();
    reads(&bens, "Hello Ben. Hello Ana. Hello world").await;
    drop(bens);
    let b = Device::start_again(b.stopped().await, &[]).await;
    let refused = b.documents().open_as(document(), "Ben", PASSWORD).await;
    assert!(
        matches!(refused, Err(Error::WrongNameOrPassword)),
        "Ana's password isn't his"
    );
    reads(&opens(&b).await.unwrap(), "Hello Ben. Hello Ana. Hello world").await;
}

#[tokio::test]
async fn a_code_works_once() {
    let a = Device::start("a", &[], &[]).await;
    let anas = a.window().await;
    let code = code_for(&a, &anas, ben(Role::Editor)).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let _bens = comes_in(&b, &code).await.unwrap();
    lists(&anas, &[person("Ben", Role::Editor, None)]).await;
    // Every device where somebody is signed in drops the slot, and keeps what became of the code.
    let dropped = async {
        while b.kept_people().dropped_key_slots.values().flatten().count() == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(WITHIN, dropped).await.unwrap();
    let refused = comes_in(&b, &code).await;
    assert!(matches!(refused, Err(Error::CodeUsed)), "{refused:?}");
    // One that got the document only afterwards never had the slot, and can't tell more than that the code is wrong.
    let c = Device::start("c", &[], &[a.address()]).await;
    let came = async {
        while c.kept_records() < a.kept_records() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(WITHIN, came).await.unwrap();
    let refused = c.documents().open_with_code(document(), "ben", &code, BENS).await;
    assert!(matches!(refused, Err(Error::CodeWrong)), "{refused:?}");
}

#[tokio::test]
async fn a_lost_code_is_replaced() {
    let a = Device::start("a", &[], &[]).await;
    let anas = a.window().await;
    let lost = code_for(&a, &anas, ben(Role::Viewer)).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let came = |before: usize| {
        let b = &b;
        async move {
            while b.kept_records() <= before {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
    };
    tokio::time::timeout(WITHIN, came(3)).await.unwrap();
    let before = b.kept_records();
    let new = code_for(&a, &anas, Invitee::Again("Ben".to_owned())).await;
    tokio::time::timeout(WITHIN, came(before)).await.unwrap();
    let refused = comes_in(&b, &lost).await;
    assert!(matches!(refused, Err(Error::CodeReplaced)), "{refused:?}");
    let bens = comes_in(&b, &new).await.unwrap();
    assert_eq!(bens.welcome().role, Role::Viewer, "as Ana chose at first");
    lists(&anas, &[person("Ben", Role::Viewer, None)]).await;
    let requests = anas.people_requests();
    let no_code = a.documents().invite(requests, Invitee::Again("Ben".to_owned())).await;
    assert!(matches!(no_code, Err(Error::NobodyInvited)), "he is there");
}

#[tokio::test]
async fn a_name_is_taken_only_once_and_only_an_owner_invites() {
    let a = Device::start("a", &[], &[]).await;
    let anas = a.window().await;
    let code = code_for(&a, &anas, ben(Role::Editor)).await;
    let invites = async |device: &Device, window: &AttachedWindow, name: &str, role| {
        let invitee = Invitee::New {
            name: name.to_owned(),
            role,
        };
        let made = device.documents().invite(window.people_requests(), invitee).await;
        made.map(drop).unwrap_err()
    };
    for name in ["Ben", " ben ", "BEN", "ana"] {
        let refused = invites(&a, &anas, name, Role::Editor).await;
        assert!(matches!(refused, Error::NameTaken), "{name}: {refused:?}");
    }
    for name in ["", "  ", &"n".repeat(201)] {
        assert!(matches!(
            invites(&a, &anas, name, Role::Editor).await,
            Error::NoUserName
        ));
    }
    assert!(matches!(
        invites(&a, &anas, "Carol", Role::Owner).await,
        Error::NotAllowed
    ));
    lists(&anas, &[person("Ben", Role::Editor, Some(InvitationState::Open))]).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let bens = comes_in(&b, &code).await.unwrap();
    assert!(matches!(
        invites(&b, &bens, "Carol", Role::Editor).await,
        Error::NotAllowed
    ));
}

/// Nobody can tell which of the two was Ben. Neither is a user, each is told and keeps their text to copy; and Ben comes in
/// with a new code on the same laptop, without starting claudia again.
#[tokio::test]
async fn must_not_break_a_code_used_on_two_devices_that_had_not_met_lets_nobody_in() {
    let a = Device::start("a", &[], &[]).await;
    let anas = a.window().await;
    let code = code_for(&a, &anas, ben(Role::Editor)).await;
    let mut b = Device::start("b", &[], &[a.address()]).await;
    let mut c = Device::start("c", &[], &[a.address()]).await;
    // Both have the invitation, then Ana's laptop is off.
    for device in [&b, &c] {
        let has_it = async {
            while device.kept_records() < 4 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(WITHIN, has_it).await.unwrap();
    }
    b.disconnect();
    c.disconnect();
    drop(anas);
    let anas_data = a.stopped().await;
    let mut bens = comes_in(&b, &code).await.unwrap();
    let mut strangers = comes_in(&c, &code).await.unwrap();
    types(&bens, "From Ben. ").await.unwrap();
    types(&strangers, "From a stranger. ").await.unwrap();

    let a = Device::start_again(anas_data, &[]).await;
    b.connect(&[a.address()]).await;
    c.connect(&[a.address()]).await;
    // Both had come before Ana opened it: her laptop says nothing while it is locked.
    let has_both = async {
        while a.kept_records() < 6 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(WITHIN, has_both).await.unwrap();
    let anas = a.window().await;
    lists(&anas, &[person("Ben", Role::Editor, Some(InvitationState::UsedTwice))]).await;
    assert_eq!(text(&anas).await, "");
    for (window, own) in [(&mut bens, "From Ben. "), (&mut strangers, "From a stranger. ")] {
        assert_eq!(told_out(window).await, WhyOut::UsedTwice);
        assert_eq!(text(window).await, own, "to be copied");
        exports(window, own).await;
        assert_eq!(types(window, "More").await, Err(EditRefusal::NotAllowed));
    }
    // With his password he still gets at his text, and is told why.
    let mut again = opens(&b).await.unwrap();
    assert_eq!(
        (again.welcome().out, again.welcome().role),
        (Some(WhyOut::UsedTwice), Role::Editor)
    );

    let new = code_for(&a, &anas, Invitee::Again("Ben".to_owned())).await;
    let bens = comes_in(&b, &new).await.unwrap();
    assert_eq!(bens.welcome().out, None);
    while again.next_event().await.is_some() {}
    assert_eq!(again.why_gone().await, WindowGone::HostEnded, "made way for him");
    // What that window still asks is not answered for him who is signed in now, nor done in his name.
    assert_eq!(again.listed_people().await, None);
    assert_eq!(again.history_lines(5).await, None);
    assert_eq!(again.branches().await, None);
    assert_eq!(again.version_vector_now().await, None);
    let refused = b
        .documents()
        .invite(again.people_requests(), Invitee::Again("Ben".to_owned()))
        .await;
    assert!(matches!(refused, Err(Error::DocumentHostEnded)));
    lists(&anas, &[person("Ben", Role::Editor, None)]).await;
    types(&bens, "Hello Ana").await.unwrap();
    reads(&anas, "Hello Ana").await;
    assert_eq!(text(&bens).await, "Hello Ana");
    // He chose the same password both times: his old slot opens by it too, and is in the document for good.
    drop(bens);
    let b = Device::start_again(b.stopped().await, &[]).await;
    let bens = opens(&b).await.unwrap();
    assert_eq!((bens.welcome().out, text(&bens).await.as_str()), (None, "Hello Ana"));
}

#[tokio::test]
async fn what_ben_writes_counts_once_anas_laptop_has_confirmed_him() {
    let a = Device::start("a", &[], &[]).await;
    let anas = a.window().await;
    let code = code_for(&a, &anas, ben(Role::Editor)).await;
    let carol = Invitee::New {
        name: "Carol".to_owned(),
        role: Role::Editor,
    };
    let carols_code = code_for(&a, &anas, carol).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let c = Device::start("c", &[], &[a.address(), b.address()]).await;
    let carols = comes_in_as("Carol", &c, &carols_code).await.unwrap();
    let carol_is_in = [
        person("Carol", Role::Editor, None),
        person("Ben", Role::Editor, Some(InvitationState::Open)),
    ];
    lists(&anas, &carol_is_in).await;
    // Ana's laptop stops next: only from it does Carol's learn that she is confirmed.
    lists(&carols, &carol_is_in).await;
    drop(anas);
    let anas_data = a.stopped().await;
    let bens = comes_in(&b, &code).await.unwrap();
    types(&bens, "Hello Ana").await.unwrap();
    // Carol's laptop has it, and shows it to nobody yet.
    let unconfirmed = person("Ben", Role::Editor, Some(InvitationState::Unconfirmed));
    lists(&carols, &[person("Carol", Role::Editor, None), unconfirmed]).await;
    assert_eq!(text(&carols).await, "");
    let a = Device::start_again(anas_data, &[b.address(), c.address()]).await;
    let anas = a.window().await;
    reads(&anas, "Hello Ana").await;
    reads(&carols, "Hello Ana").await;
}

/// The device refuses it, whatever the window asks, and no other device takes a step of his.
#[tokio::test]
async fn ben_may_only_look() {
    let a = Device::start("a", &[], &[]).await;
    let anas = a.window().await;
    types(&anas, "Hello world").await.unwrap();
    let code = code_for(&a, &anas, ben(Role::Viewer)).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let mut bens = comes_in(&b, &code).await.unwrap();
    reads(&bens, "Hello world").await;
    assert_eq!(types(&bens, "No").await, Err(EditRefusal::NotAllowed));
    types(&anas, "Oh. ").await.unwrap();
    reads(&bens, "Oh. Hello world").await;
    exports(&bens, "Oh. Hello world").await;
    while let Some(event) = bens.event_now() {
        assert!(!matches!(event, WindowEvent::StepsListed { .. }), "no history");
    }
    let a5 = PageSetup::new(
        419_528,
        595_276,
        PageOrientation::Portrait,
        PageMargins::default(),
        true,
    )
    .unwrap();
    let request = || RequestToken("2".to_owned());
    assert_eq!(bens.set_page(request(), a5).await, Err(EditRefusal::NotAllowed));
    assert_eq!(anas.set_page(request(), a5).await, Ok(()));
    let has_the_page = async { while bens.next_event().await.unwrap() != WindowEvent::Page(a5) {} };
    tokio::time::timeout(WITHIN, has_the_page).await.unwrap();
    assert_eq!(bens.page().await, Some(a5), "he prints the same pages");
    // A changed claudia could make a step for him all the same.
    lists(&anas, &[person("Ben", Role::Viewer, None)]).await;
    let forged = Author::signed_in(&b.file(), "Ben", BENS).types("No", 1);
    a.types(&forged).await;
    let has_it = async {
        while !anas.version_vector_now().await.unwrap().contains(forged[0].id) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(WITHIN, has_it).await.unwrap();
    assert_eq!(text(&anas).await, "Oh. Hello world");
    // One that says it is Ana's isn't even kept, as she didn't sign it (D3360).
    let ana = anas.welcome().present[0].author;
    let forged = Author::signed_in(&b.file(), "Ben", BENS).by(ana).types("No", 1);
    a.types(&forged).await;
    assert!(!anas.version_vector_now().await.unwrap().contains(forged[0].id));
    assert_eq!(text(&anas).await, "Oh. Hello world");
    let Ok(kept) = claudia_document_file::read(&a.file()).unwrap().step(forged[0].id);
    assert_eq!(kept, None);
}

/// Ana has the document open on the laptop Ben wants to come in on: he is told so, and his code is not used up.
#[tokio::test]
async fn two_people_on_one_computer() {
    let a = Device::start("a", &[], &[]).await;
    let anas = a.window().await;
    let code = code_for(&a, &anas, ben(Role::Editor)).await;
    let refused = comes_in(&a, &code).await;
    assert!(
        matches!(&refused, Err(Error::SignedInAsAnother(UserName(name))) if name == "Ana"),
        "{refused:?}"
    );
    let weak = a.documents().open_with_code(document(), "Ben", &code, "garden").await;
    assert!(matches!(weak, Err(Error::WeakPassword)), "{weak:?}");
    drop(anas);
    let a = Device::start_again(a.stopped().await, &[]).await;
    drop(comes_in(&a, &code).await.unwrap());
    let refused = a.documents().open_as(document(), "Ana", PASSWORD).await;
    assert!(matches!(refused, Err(Error::SignedInAsAnother(_))), "{refused:?}");
    let a = Device::start_again(a.stopped().await, &[]).await;
    drop(a.window().await);
    let a = Device::start_again(a.stopped().await, &[]).await;
    drop(opens(&a).await.unwrap());
}

/// Must not break: E18.9. The same over real connections: Ana's laptop invites Ben while her desktop, not connected, confirms Carol with new keys. Once all
/// are connected, Ben gets these without asking and reads what Carol wrote with them (D3276, D3360).
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_who_was_invited_apart_reads_what_was_written_with_other_keys() {
    let laptop = Device::start("laptop", &[], &[]).await;
    let anas = laptop.window().await;
    let carol = Invitee::New {
        name: "Carol".to_owned(),
        role: Role::Editor,
    };
    let carols_code = code_for(&laptop, &anas, carol).await;
    let mut desktop = Device::start("desktop", &[], &[laptop.address()]).await;
    let has_the_invitation = async {
        while desktop.kept_records() < laptop.kept_records() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(WITHIN, has_the_invitation).await.unwrap();
    desktop.disconnect();

    let bens_code = code_for(&laptop, &anas, ben(Role::Editor)).await;
    let bens_laptop = Device::start("ben", &[], &[laptop.address()]).await;
    let bens = comes_in(&bens_laptop, &bens_code).await.unwrap();
    let is_in = |name: &str| person(name, Role::Editor, None);
    let invited = |name: &str| person(name, Role::Editor, Some(InvitationState::Open));
    lists(&bens, &[is_in("Ben"), invited("Carol")]).await;
    // Her laptop is off before her desktop connects, which would find it.
    drop(anas);
    let anas_data = laptop.stopped().await;
    desktop.connect(&[]).await;
    let at_the_desktop = desktop.window().await;
    let carols_laptop = Device::start("carol", &[], &[desktop.address()]).await;
    let carols = comes_in_as("Carol", &carols_laptop, &carols_code).await.unwrap();
    lists(&carols, &[is_in("Carol")]).await;
    lists(&at_the_desktop, &[is_in("Carol")]).await;
    types(&carols, "From Carol").await.unwrap();
    reads(&at_the_desktop, "From Carol").await;

    let laptop = Device::start_again(anas_data, &[desktop.address(), bens_laptop.address()]).await;
    let anas = laptop.window().await;
    reads(&bens, "From Carol").await;
    types(&bens, "From Ben. ").await.unwrap();
    for window in [&anas, &at_the_desktop, &carols] {
        reads(window, "From Ben. From Carol").await;
    }
}

/// Must not break: E18.9. A device that lacks a line with keys which a record names says what it has once more, and gets the line without connecting anew.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_device_asks_its_connections_for_keys_that_are_missing() {
    let laptop = Device::start("laptop", &[], &[]).await;
    let desktop = Device::start("desktop", &[], &[]).await;
    let _at_the_desktop = desktop.window().await;
    let anas = laptop.window().await;
    code_for(&laptop, &anas, ben(Role::Editor)).await;
    let made = laptop.kept_people();
    let mut other = Scripted::dial(desktop.address(), document()).await;
    assert!(other.hears_hello_for(document()).await);
    let had = other.people_have().await;
    other.send(&Message::PeopleHave(had.clone())).await;
    other.send(&Message::Have(Have::default())).await;
    other.send(&Message::CaughtUp).await;
    let records = PeopleBytes {
        records: made.records.iter().map(|record| record.bytes.clone()).collect(),
        ..PeopleBytes::default()
    };
    other.send(&Message::People(records)).await;
    let asks = async {
        loop {
            if let Message::PeopleHave(have) = other.message().await {
                return have;
            }
        }
    };
    let has = tokio::time::timeout(WITHIN, asks).await.unwrap();
    assert_eq!(has.epoch_keys, had.epoch_keys);
    assert_eq!(has.records.len(), made.records.len());
    let lacks = made
        .epoch_keys
        .iter()
        .filter(|line| !has.epoch_keys.contains(&line.hash));
    let lines = PeopleBytes {
        epoch_keys: lacks.map(|line| line.bytes.clone()).collect(),
        ..PeopleBytes::default()
    };
    assert_ne!(lines, PeopleBytes::default());
    other.send(&Message::People(lines)).await;
    let has_them = async {
        while desktop.kept_people().epoch_keys.len() < made.epoch_keys.len() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(WITHIN, has_them).await.unwrap();
}

/// Must not break: E18.9. Ben may only look: Ana sees where he is, though his opening has written nothing, and nothing of it stays in a file.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_who_only_looks_is_seen_and_leaves_nothing_in_the_file() {
    let a = Device::start("a", &[], &[]).await;
    let mut anas = a.window().await;
    types(&anas, "Hello world").await.unwrap();
    let code = code_for(&a, &anas, ben(Role::Viewer)).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let bens = comes_in(&b, &code).await.unwrap();
    reads(&bens, "Hello world").await;
    bens.look(None);
    let seen = async {
        loop {
            match anas.next_event().await {
                Some(WindowEvent::People(places)) => {
                    let is_ben = |place: &WindowPlace| {
                        matches!(&place.window, PlaceWindow::OtherDevice(window) if window.name.as_deref() == Some("Ben"))
                            && place.caret.is_some()
                    };
                    if places.iter().any(is_ben) {
                        return;
                    }
                }
                Some(_) => {}
                None => tokio::time::sleep(WITHIN).await,
            }
        }
    };
    tokio::time::timeout(WITHIN, seen).await.unwrap();
    for device in [&a, &b] {
        let Ok(openings) = claudia_document_file::read(&device.file()).unwrap().openings();
        assert_eq!(openings.len(), 2, "that which created it, and Ana's");
    }
}
