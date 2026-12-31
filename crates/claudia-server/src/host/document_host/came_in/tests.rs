//! Several devices of one document that invite, come in, type and pass on what they have, without a connection: what each
//! keeps, and that all agree in the end.

use std::sync::Arc;

use claudia_core::people::{EpochAccess, EpochForWriting, InvitationState, KeyHolders, WhyOut};
use claudia_core::replication::{
    AllowAll, Branch, Dot, Key, LockKind, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
};
use claudia_core::storage::{MemoryStore, SealedLock, SealedStep};
use claudia_encrypt::{KeySlotTry, PasswordCost, ReceivingKeyPair, SigningKeyPair, open_key_slot};

use super::*;
use crate::host::connections::{ConnectionEvent, ConnectionKey, LockEntries};
use crate::host::{
    EditRefusal, ListedPerson, PeerPlace, PeerWindowPlace, PresenceBody, PresenceBranch, PresenceCaret, RequestToken,
    TextEdit, ToPeer, WindowCharId, WindowEvent, WindowId,
};
use crate::program::{DocumentFolder, DocumentId, Settings};
use crate::sign_in::OneTimeCode;
use crate::sign_in::invitations::{come_in, invitation};
use crate::signed_in::{PASSWORD, founder, founding_author};

mod agreeing;

const THESIS: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(1),
    counter: 1,
});

/// Where what another device made comes from: a connection that is gone already.
const FROM_ANOTHER: Option<ConnectionKey> = Some(ConnectionKey(u64::MAX));

/// The clock of every device.
const NOW: HostNow = HostNow { wall_seconds: 100 };

/// One device with the document: its document host and, once somebody signed in, their window.
struct Device {
    host: DocumentHost<MemoryStore>,
    window: Option<WindowId>,
    /// What the window was told.
    told: Vec<WindowEvent>,
}

impl Device {
    /// A device with the document as Ana created it, locked. The folder of `name` is deleted at once, but for what is written
    /// in it later.
    fn locked(name: &str) -> Self {
        let mut device = Self::on(name, MemoryStore::default());
        device.gets_what_ana_created();
        device
    }

    /// A device on what `store` keeps, nobody signed in.
    fn on(name: &str, store: MemoryStore) -> Self {
        let folder = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-came-in-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let opened = DocumentFolder::open(&folder, folder.join("Thesis.claudia")).unwrap();
        let host = DocumentHost::open(opened, &Settings::default(), |_| Ok(store)).unwrap();
        let _ = std::fs::remove_dir_all(&folder);
        Self {
            host,
            window: None,
            told: Vec::new(),
        }
    }

    fn gets_what_ana_created(&mut self) {
        let mut created = Replica::new(THESIS.creating_step().opening);
        let first_break = Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after: None,
            text: PARAGRAPH_BREAK.to_string(),
        }]);
        let step = created
            .create(founding_author(THESIS), 0, first_break, &AllowAll)
            .unwrap();
        self.host.receive(None, &SealedStep::seal(step), NOW).unwrap();
        self.host
            .take_people(None, founder(THESIS).people.clone(), NOW)
            .unwrap();
    }

    /// A device of Ana's, on which she signed in.
    fn anas(name: &str) -> Self {
        let mut device = Self::locked(name);
        device.signs_in(founder(THESIS).holder());
        device
    }

    fn signs_in(&mut self, who: crate::host::SlotHolder) {
        let output = self.host.sign_in(who, NOW).unwrap();
        self.told.extend(output.windows.into_iter().map(|(_, event)| event));
        self.window = self.host.attach(NOW).map(|(attached, _)| attached.window);
    }

    /// Ana invites Ben on this device, or makes him a new code; `None` when he is there.
    fn invites_ben(&mut self, role: Role) -> Option<OneTimeCode> {
        self.invites("Ben", role)
    }

    /// As [`invites_ben`](Self::invites_ben), for who is called `name`.
    fn invites(&mut self, name: &str, role: Role) -> Option<OneTimeCode> {
        let new = Invitee::New {
            name: name.to_owned(),
            role,
        };
        let invitee = [new, Invitee::Again(name.to_owned())]
            .into_iter()
            .find(|invitee| self.host.may_invite(invitee).is_ok())?;
        let (name, first) = self.host.may_invite(&invitee).unwrap();
        let (code, made) = invitation(THESIS, first, &name, PasswordCost::cheap()).unwrap();
        let output = self.host.invite(&invitee, made, NOW).unwrap();
        self.told.extend(output.windows.into_iter().map(|(_, event)| event));
        Some(code)
    }

    /// Somebody comes in as Ben on this device, with `code`.
    fn ben_comes_in(&mut self, code: &OneTimeCode) -> Result<(), Error> {
        self.comes_in("Ben", code)
    }

    /// As [`ben_comes_in`](Self::ben_comes_in), as who is called `name`.
    fn comes_in(&mut self, name: &str, code: &OneTimeCode) -> Result<(), Error> {
        let kept = self.host.kept_people().unwrap();
        let came = come_in(THESIS, &kept, name, code, PASSWORD, PasswordCost::cheap())?;
        self.host
            .take_in_order(came.key_slot, came.epoch_keys, came.record, NOW);
        self.signs_in(came.holder);
        Ok(())
    }

    /// Types `text` at the head of the first paragraph.
    fn types(&mut self, text: &str) -> Result<(), EditRefusal> {
        let edit = TextEdit {
            after: Some(WindowCharId::Real(THESIS.creating_step())),
            remove: None,
            text: text.to_owned(),
        };
        let window = self.window.ok_or(EditRefusal::NotAllowed)?;
        let (done, _) = self.host.replace_text(window, RequestToken("1".to_owned()), edit, NOW);
        done.map(|_| ())
    }

    /// Sets the page in the window: a command, not typing.
    fn sets_the_page(&mut self) -> Result<(), EditRefusal> {
        let margins = claudia_exchange::PageMargins::default();
        let upright = claudia_exchange::PageOrientation::Portrait;
        let page = claudia_exchange::PageSetup::new(419_528, 595_276, upright, margins, true).unwrap();
        let window = self.window.ok_or(EditRefusal::NotAllowed)?;
        self.host.set_page(window, RequestToken("2".to_owned()), &page, NOW).0
    }

    /// The text the window shows, the live session ended.
    fn text(&mut self) -> String {
        let Some(window) = self.window else {
            return String::new();
        };
        let (shown, _) = self.host.shown_text_now(window, NOW);
        let paragraphs = shown.unwrap().paragraphs.into_iter();
        paragraphs
            .flat_map(|paragraph| paragraph.chunks)
            .map(|chunk| chunk.text)
            .collect()
    }

    /// Everything this device has, one thing at a time.
    fn has(&mut self) -> Vec<Thing> {
        self.text();
        let kept = self.host.kept_people().unwrap();
        let steps = self
            .host
            .store()
            .missing_from(&claudia_core::replication::VersionVector::default())
            .unwrap();
        let locks = self.host.store().locks().unwrap();
        let lines = kept.epoch_keys.into_iter().map(|line| line.bytes);
        let records = kept.records.into_iter().map(|record| record.bytes);
        let slots = kept.key_slots.into_iter().map(|slot| slot.bytes);
        let things = steps
            .into_iter()
            .map(Thing::Step)
            .chain(locks.into_iter().map(Thing::Lock));
        let things = things.chain(lines.map(Thing::Keys)).chain(records.map(Thing::Record));
        things.chain(slots.map(Thing::Slot)).collect()
    }

    fn takes(&mut self, thing: &Thing) {
        let people = |epoch_keys, records, key_slots| PeopleBytes {
            epoch_keys,
            records,
            key_slots,
        };
        let output = match thing.clone() {
            Thing::Step(step) => self.host.receive(None, &step, NOW),
            Thing::Lock(entry) => {
                let entries = vec![entry];
                self.host
                    .receive_locks(None, &LockEntries { entries, floor: None }, NOW)
            }
            Thing::Record(record) => {
                self.host
                    .take_people(FROM_ANOTHER, people(Vec::new(), vec![record], Vec::new()), NOW)
            }
            Thing::Slot(slot) => self
                .host
                .take_people(FROM_ANOTHER, people(Vec::new(), Vec::new(), vec![slot]), NOW),
            Thing::Keys(line) => self
                .host
                .take_people(FROM_ANOTHER, people(vec![line], Vec::new(), Vec::new()), NOW),
        };
        self.told
            .extend(output.unwrap().windows.into_iter().map(|(_, event)| event));
    }

    fn takes_all_of(&mut self, other: &mut Self) {
        for thing in other.has() {
            self.takes(&thing);
        }
    }

    /// It is long after anything came: what waited for a time is done, also giving keys.
    fn waits(&mut self) {
        let output = self.host.tick(HostNow {
            wall_seconds: NOW.wall_seconds + 11,
        });
        self.told.extend(output.windows.into_iter().map(|(_, event)| event));
    }

    /// Whether who is signed in, if they count, has the keys of every epoch, and nothing is left to be done for anybody else.
    fn has_all_keys(&self) -> bool {
        let Some(signed_in) = self.host.signed_in().filter(|_| self.host.why_out().is_none()) else {
            return true;
        };
        let read = signed_in.part.as_ref().unwrap().read();
        let epochs = read.records.iter();
        let mut epochs = epochs.filter(|(_, record)| matches!(record.change, PeopleChange::EpochBegun { .. }));
        epochs.all(|(id, _)| read.keys.of(*id).is_some()) && signed_in.epochs.as_ref().unwrap().to_do().is_none()
    }

    /// How many lines with keys are here.
    fn lines(&self) -> usize {
        self.host.kept_people().unwrap().epoch_keys.len()
    }

    /// Who is listed beside Ana, and how they stand.
    fn others(&self) -> Vec<(String, Option<InvitationState>)> {
        let listed = self.host.listed_people().into_iter().skip(1);
        listed
            .map(|ListedPerson { name, invited, .. }| (name, invited))
            .collect()
    }

    fn slots(&self) -> usize {
        self.host.kept_people().unwrap().key_slots.len()
    }
}

/// Something a device passes on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Thing {
    Step(SealedStep),
    Lock(SealedLock),
    Keys(Vec<u8>),
    Record(Vec<u8>),
    Slot(Vec<u8>),
}

fn listed(name: &str, state: Option<InvitationState>) -> (String, Option<InvitationState>) {
    (name.to_owned(), state)
}

/// The number of slots would otherwise say how many users and open invitations a document has (D3194).
#[test]
fn the_number_of_key_slots_stays_a_multiple_of_8() {
    let mut ana = Device::anas("slots-ana");
    assert_eq!(ana.slots(), 8);
    let code = ana.invites_ben(Role::Editor).unwrap();
    assert_eq!(ana.slots(), 8);
    let new = ana.invites_ben(Role::Editor).unwrap();
    assert_eq!(ana.slots(), 8, "the slot of the lost code is gone");
    let mut ben = Device::locked("slots-ben");
    ben.takes_all_of(&mut ana);
    // His device never had the slot of the lost code, so it can't tell more.
    assert!(matches!(ben.ben_comes_in(&code), Err(Error::CodeWrong)));
    ben.ben_comes_in(&new).unwrap();
    ana.takes_all_of(&mut ben);
    ben.takes_all_of(&mut ana);
    assert_eq!((ana.slots(), ben.slots()), (8, 8));
    let slots = |device: &Device| -> BTreeSet<KeySlotHash> {
        let kept = device.host.kept_people().unwrap();
        kept.key_slots.into_iter().map(|slot| slot.hash).collect()
    };
    assert_eq!(slots(&ana), slots(&ben));
    for number in 0..8 {
        let name = format!("Reader {number}");
        let invitee = Invitee::New {
            name,
            role: Role::Viewer,
        };
        let (name, first) = ana.host.may_invite(&invitee).unwrap();
        let (_, made) = invitation(THESIS, first, &name, PasswordCost::cheap()).unwrap();
        ana.host.invite(&invitee, made, NOW).unwrap();
        assert_eq!(ana.slots() % 8, 0, "{number}");
    }
    assert_eq!(ana.slots(), 16);
}

/// What Ben typed before Ana's device knew him shows there at once when it confirms him, its words in the history too; and the
/// claims he made till then hold nobody up afterwards.
#[test]
fn confirming_somebody_shows_what_they_wrote_and_no_claim_from_before() {
    let mut ana = Device::anas("confirming-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    let mut ben = Device::locked("confirming-ben");
    ben.takes_all_of(&mut ana);
    ben.ben_comes_in(&code).unwrap();
    ben.types("Hello").unwrap();
    // In a session still open: its claim has no release.
    let claimed = ben
        .host
        .replica()
        .unwrap()
        .lock_entries()
        .into_iter()
        .find(|entry| matches!(entry.kind, LockKind::Claim { .. }));
    let claimed = claimed.unwrap().id;
    for thing in ben.has() {
        if !matches!(&thing, Thing::Lock(entry) if entry.id != claimed) {
            ana.takes(&thing);
        }
    }
    assert_eq!(ana.others(), [listed("Ben", None)]);
    assert_eq!(ana.text(), "Hello");
    assert!(
        ana.told
            .iter()
            .any(|event| matches!(event, WindowEvent::StepsListed { .. }))
    );
    assert_eq!(
        ana.host
            .replica()
            .unwrap()
            .claims(&claudia_core::replication::Branch::Main),
        [] as [&_; 0]
    );
    ana.types("Oh. ").unwrap();
}

/// Ana typed on as the news came: her words are kept.
#[test]
fn what_is_being_typed_is_kept_as_somebody_is_confirmed() {
    let mut ana = Device::anas("typing-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    let mut ben = Device::locked("typing-ben");
    ben.takes_all_of(&mut ana);
    ben.ben_comes_in(&code).unwrap();
    ben.types("Ben. ").unwrap();
    ana.types("Ana. ").unwrap();
    ana.takes_all_of(&mut ben);
    ana.types("More. ").unwrap();
    let text = ana.text();
    assert!(
        ["Ana. ", "Ben. ", "More. "].iter().all(|words| text.contains(words)),
        "{text}"
    );
    ben.takes_all_of(&mut ana);
    assert_eq!(ben.text(), text);
}

/// Two devices of Ana's: on one she replaced Ben's code as the other confirmed him. The new code counts (D3195), what he wrote
/// goes from her text and its lines from the history, and he is told.
#[test]
fn a_confirmed_user_whose_code_was_replaced_meanwhile_is_out() {
    let mut laptop = Device::anas("crossing-laptop");
    let code = laptop.invites_ben(Role::Editor).unwrap();
    let mut desktop = Device::anas("crossing-desktop");
    desktop.takes_all_of(&mut laptop);
    let mut ben = Device::locked("crossing-ben");
    ben.takes_all_of(&mut laptop);
    ben.ben_comes_in(&code).unwrap();
    ben.types("Hello").unwrap();
    laptop.takes_all_of(&mut ben);
    laptop.types("Oh. ").unwrap();
    assert_eq!(laptop.text(), "Oh. Hello");
    let lines = laptop.host.history_lines(100).len();
    let new = desktop.invites_ben(Role::Editor).unwrap();
    laptop.takes_all_of(&mut desktop);
    assert_eq!(laptop.text(), "Oh. ");
    assert_eq!(laptop.host.history_lines(100).len(), lines - 1);
    assert_eq!(laptop.others(), [listed("Ben", Some(InvitationState::Open))]);
    ben.takes_all_of(&mut laptop);
    assert_eq!(ben.host.why_out(), Some(WhyOut::Replaced));
    assert!(ben.told.contains(&WindowEvent::Out(WhyOut::Replaced)));
    assert_eq!(
        (ben.text().as_str(), ben.types("x")),
        ("Oh. Hello", Err(EditRefusal::NotAllowed))
    );
    // On his laptop the document host ends for who comes with the new code.
    let kept = ben.host.kept_people().unwrap();
    let again = come_in(THESIS, &kept, "Ben", &new, PASSWORD, PasswordCost::cheap()).unwrap();
    assert!(ben.host.makes_way_for(&again.holder) && !laptop.host.makes_way_for(&again.holder));
}

/// Carol's laptop met Ben's before anybody had confirmed him: what he wrote apart counts only later, and she is told then.
#[test]
fn a_branch_somebody_wrote_on_before_they_were_confirmed_is_noted_once_they_are() {
    let mut ana = Device::anas("noted-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    let mut desktop = Device::anas("noted-desktop");
    desktop.takes_all_of(&mut ana);
    let mut ben = Device::locked("noted-ben");
    ben.takes_all_of(&mut ana);
    ben.ben_comes_in(&code).unwrap();
    // Apart since he met somebody, and writing there.
    let (connection, theirs, _) = ben.host.attach_connection(crate::host::ToPeer::SOME, NOW);
    ben.host.keep_first_have(connection, theirs);
    ben.host.caught_up_received(connection, NOW);
    ben.host.detach_connection(connection);
    ben.host.device_apart(NOW);
    ben.types("Apart. ").unwrap();
    // His steps come before his record.
    let mut things = ben.has();
    things.sort_by_key(|thing| matches!(thing, Thing::Record(_)));
    let (records, rest): (Vec<_>, Vec<_>) = things.into_iter().partition(|thing| matches!(thing, Thing::Record(_)));
    for thing in &rest {
        desktop.takes(thing);
    }
    assert_eq!(desktop.host.branches().others, []);
    for thing in &records {
        desktop.takes(thing);
    }
    let others = desktop.host.branches().others;
    assert_eq!(others.len(), 1, "{others:?}");
    assert_eq!(others[0].author_name.as_deref(), Some("Ben"));
    assert!(
        desktop
            .told
            .iter()
            .any(|event| matches!(event, WindowEvent::OtherWroteApart(_)))
    );
    assert_eq!(desktop.text(), "", "it stays apart");

    // Carol comes in too: of Ben's branch nobody is told again.
    desktop.told.clear();
    let code = desktop.invites("Carol", Role::Editor).unwrap();
    let mut carol = Device::locked("noted-carol");
    carol.takes_all_of(&mut desktop);
    carol.comes_in("Carol", &code).unwrap();
    desktop.takes_all_of(&mut carol);
    assert_eq!(desktop.others(), [listed("Ben", None), listed("Carol", None)]);
    let told_again = |event: &WindowEvent| matches!(event, WindowEvent::OtherWroteApart(_));
    assert!(!desktop.told.iter().any(told_again), "{:?}", desktop.told);
}

/// Ana wrote too, on a device that met nobody yet: a step of his that does not count is none she is told of at the first meeting,
/// and once he is confirmed she is told once.
#[test]
fn who_is_not_confirmed_at_the_first_meeting_is_told_of_once_they_are() {
    let mut ana = Device::anas("first-met-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    let mut desktop = Device::anas("first-met-desktop");
    desktop.takes_all_of(&mut ana);
    let mut ben = Device::locked("first-met-ben");
    ben.takes_all_of(&mut ana);
    ben.ben_comes_in(&code).unwrap();
    let (connection, theirs, _) = ben.host.attach_connection(crate::host::ToPeer::SOME, NOW);
    ben.host.keep_first_have(connection, theirs);
    ben.host.caught_up_received(connection, NOW);
    ben.host.detach_connection(connection);
    ben.host.device_apart(NOW);
    ben.types("Apart. ").unwrap();
    let things = ben.has();
    desktop.types("Here. ").unwrap();
    desktop.text();

    let (connection, _, _) = desktop.host.attach_connection(crate::host::ToPeer::SOME, NOW);
    let (_, bens, _) = ben.host.attach_connection(crate::host::ToPeer::SOME, NOW);
    desktop.host.keep_first_have(connection, bens);
    let is_record = |thing: &&Thing| matches!(thing, Thing::Record(_));
    for thing in things.iter().filter(|thing| !is_record(thing)) {
        desktop.takes(thing);
    }
    assert_eq!(desktop.host.met.also_wrote, None);
    for thing in things.iter().filter(is_record) {
        desktop.takes(thing);
    }
    let output = desktop.host.caught_up_received(connection, NOW);
    desktop.told.extend(output.windows.into_iter().map(|(_, event)| event));
    let of_ben = |event: &&WindowEvent| matches!(event, WindowEvent::OtherWroteApart(_));
    assert_eq!(desktop.told.iter().filter(of_ben).count(), 1, "{:?}", desktop.told);
    assert_eq!(desktop.host.branches().others.len(), 1);
}

/// What somebody releases before they are confirmed counts nowhere else, so what the file came with is let go only then.
#[test]
fn what_a_file_came_with_is_let_go_once_who_came_in_is_confirmed() {
    let mut ana = Device::anas("let-go-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    let mut ben = Device::locked("let-go-ben");
    ben.takes_all_of(&mut ana);
    ana.types("Hello").unwrap();
    let claim = ana.host.replica().unwrap().unreleased_claims()[0];
    let entry = ana.host.replica().unwrap().lock_entries()[0].clone();
    ben.takes(&Thing::Lock(SealedLock::seal(&entry)));
    ben.ben_comes_in(&code).unwrap();
    ben.host.met.to_let_go = vec![claim];
    let mut output = HostOutput::default();
    ben.host.settle_what_was_met(&mut output, NOW);
    assert_eq!(ben.host.replica().unwrap().unreleased_claims(), [claim]);
    assert_eq!(ben.host.met.to_let_go, [claim]);
    ana.takes_all_of(&mut ben);
    for thing in ana.has() {
        if matches!(thing, Thing::Record(_)) {
            ben.takes(&thing);
        }
    }
    assert_eq!(ben.host.replica().unwrap().unreleased_claims(), []);
    assert_eq!(ben.host.met.to_let_go, []);
}

/// Ben came in, wrote apart, and removed the last place before an owner's device confirmed him, while a claim of Ana's still held
/// words he touched. On main, what he wrote would be hidden behind it: his releases count only once he is confirmed. He waits for
/// nobody all the same.
#[test]
fn who_is_not_confirmed_goes_on_on_their_branch_without_the_last_place() {
    let mut ana = Device::anas("alone-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    let mut ben = Device::locked("alone-ben");
    ben.takes_all_of(&mut ana);
    ana.types("Hello").unwrap();
    let entry = ana.host.replica().unwrap().lock_entries()[0].clone();
    ben.takes(&Thing::Lock(SealedLock::seal(&entry)));
    ben.ben_comes_in(&code).unwrap();
    let (connection, theirs, _) = ben.host.attach_connection(crate::host::ToPeer::SOME, NOW);
    ben.host.keep_first_have(connection, theirs);
    ben.host.caught_up_received(connection, NOW);
    ben.host.detach_connection(connection);
    ben.host.device_apart(NOW);
    ben.types("Apart. ").unwrap();
    let (done, output) = ben.host.no_place_left(NOW);
    let nobody = WindowEvent::Connected {
        connected: false,
        apart: false,
    };
    assert!(
        done && output
            .windows
            .iter()
            .all(|(_, event)| !matches!(event, WindowEvent::Connected { apart: true, .. }))
    );
    assert!(
        output.windows.iter().any(|(_, event)| *event == nobody),
        "{:?}",
        output.windows
    );
    let welcome = ben.host.attach(NOW).unwrap().0.welcome;
    assert!(!welcome.apart && !ben.host.waits_to_go_apart());
    assert!(ben.host.is_apart());
    assert_eq!(ben.text(), "Apart. ");
    // Confirmed: the claim goes, and what he wrote is on main.
    ana.takes_all_of(&mut ben);
    for thing in ana.has() {
        if matches!(thing, Thing::Record(_)) {
            ben.takes(&thing);
        }
    }
    assert_eq!(ben.host.replica().unwrap().unreleased_claims(), []);
    assert!(!ben.host.is_apart());
    assert_eq!(ben.text(), "Apart. ");
    assert_eq!(*ben.host.branch(), Branch::Main);
}

/// Ben, a user already, comes in with Carol's code too, under the keys he has. Were he confirmed as Carol as well, nobody could
/// tell which of the two he is, and he would be neither.
#[test]
fn somebody_who_is_there_is_not_confirmed_under_a_second_name() {
    let mut ana = Device::anas("second-name-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    let mut ben = Device::locked("second-name-ben");
    ben.takes_all_of(&mut ana);
    ben.ben_comes_in(&code).unwrap();
    ana.takes_all_of(&mut ben);
    let carols = ana.invites("Carol", Role::Viewer).unwrap();

    let kept = ana.host.kept_people().unwrap();
    let slots: Vec<&[u8]> = kept.key_slots.iter().map(|slot| slot.bytes.as_slice()).collect();
    let salt = crate::sign_in::salt_of(THESIS);
    let tried = claudia_encrypt::open_key_slot(&slots, salt, "Carol", carols.secret()).unwrap();
    let claudia_encrypt::KeySlotTry::Opened { slots, key } = tried else {
        panic!("Carol's code opens her slot");
    };
    let Some(claudia_core::people::CodeState::Open(invitation)) = ana.host.people().unwrap().code(&key.locator())
    else {
        panic!("Carol's code is open");
    };
    let signed_in = ben.host.signed_in().unwrap();
    let signing = signed_in.signing.as_ref().unwrap();
    let proof = signing.sign(claudia_encrypt::SignedKind::Acceptance, &invitation.0);
    let codes_key = &slots[0].1.signing;
    let record = PeopleRecord {
        signer: people_records::public_key(codes_key),
        knew: [invitation].into(),
        change: PeopleChange::Accepted {
            invitation,
            user: signed_in.user,
            keys: ben.host.own().unwrap().keys.clone(),
            key_slot: KeySlotHash([1; 32]),
            proof: proof.unwrap().to_vec(),
            own_entries: [].into(),
        },
    };
    let anas = ana.host.signed_in().unwrap();
    let (epochs, part) = (anas.epochs.as_ref().unwrap(), anas.part.as_ref().unwrap());
    let sealed = epochs.seal(part, &record, codes_key).unwrap().unwrap();
    ana.takes(&Thing::Record(sealed));
    let carol = listed("Carol", Some(InvitationState::Unconfirmed));
    assert_eq!(ana.others(), [listed("Ben", None), carol]);
}

/// A stranger's release lets nothing go, so the claim it names is still to be let go.
#[test]
fn a_release_that_does_not_count_hides_no_dead_claim() {
    let mut ana = Device::anas("released-ana");
    ana.types("Hello").unwrap();
    let claim = ana.host.replica().unwrap().unreleased_claims()[0];
    let mut stranger = Replica::new(OpeningId::from_random(0x5));
    for step in ana.host.replica().unwrap().history().steps() {
        stranger.receive(step.clone(), &AllowAll).unwrap();
    }
    for entry in ana.host.replica().unwrap().lock_entries() {
        stranger.receive_lock(entry.clone(), &AllowAll).unwrap();
    }
    let release = stranger.release(AuthorId(0x5), 0, claim).unwrap().clone();
    ana.takes(&Thing::Lock(SealedLock::seal(&release)));
    assert_eq!(ana.host.replica().unwrap().unreleased_claims(), [claim]);
}

/// Two who are both out would otherwise end the document for each other again and again.
#[test]
fn nobody_who_is_out_has_somebody_else_make_way() {
    let mut ana = Device::anas("ways-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    let mut ben = Device::locked("ways-ben");
    ben.takes_all_of(&mut ana);
    let kept = ben.host.kept_people().unwrap();
    let other = come_in(THESIS, &kept, "Ben", &code, "Garden-2028", PasswordCost::cheap()).unwrap();
    ben.ben_comes_in(&code).unwrap();
    ben.host
        .take_in_order(other.key_slot, other.epoch_keys, other.record, NOW);
    // Ana's laptop hears of both at once.
    let kept = ben.host.kept_people().unwrap();
    let both = PeopleBytes {
        epoch_keys: kept.epoch_keys.into_iter().map(|line| line.bytes).collect(),
        records: kept.records.into_iter().map(|record| record.bytes).collect(),
        key_slots: Vec::new(),
    };
    ana.host.take_people(None, both, NOW).unwrap();
    ben.takes_all_of(&mut ana);
    assert_eq!(ben.host.why_out(), Some(WhyOut::UsedTwice));
    assert!(!ben.host.makes_way_for(&other.holder));
    assert!(matches!(
        ben.host.sign_in(other.holder, NOW),
        Err(Error::SignedInAsAnother(_))
    ));
}

/// Names reach no log, not even as somebody prints what they debug (coding standards §6).
#[test]
fn no_name_is_in_what_debug_prints() {
    let mut ana = Device::anas("debug-ana");
    ana.invites_ben(Role::Editor).unwrap();
    let invitee = Invitee::Again("Ben".to_owned());
    let printed = format!("{:?} {invitee:?}", ana.host.listed_people());
    assert!(printed.contains("Editor") && printed.contains("Open"), "{printed}");
    assert!(!printed.contains("Ben") && !printed.contains("Ana"), "{printed}");
}

/// Must not break: E18.9. The key risk of coming in: until an owner's device confirms him, what others write is sealed for the pair of
/// his invitation (D3260). Did his own slot not hold it, he could read nothing of it after a restart.
#[test]
fn must_not_break_who_came_in_keeps_what_the_invitation_receives_keys_with() {
    let mut ana = Device::anas("keeps-the-pair");
    let code = ana.invites_ben(Role::Editor).unwrap();
    let kept = ana.host.kept_people().unwrap();
    let KeySlotTry::Opened { slots, .. } = open_slot(&kept, code.secret()) else {
        panic!("the code opens its slot")
    };
    let invitations = slots[0].1.receiving.public().unwrap();
    let mut ben = Device::locked("keeps-the-pair-ben");
    ben.takes_all_of(&mut ana);
    ben.ben_comes_in(&code).unwrap();
    let KeySlotTry::Opened { slots, .. } = open_slot(&ben.host.kept_people().unwrap(), PASSWORD) else {
        panic!("his password opens his slot")
    };
    let held = &slots[0].1;
    assert_eq!(
        held.invitation_receiving.as_ref().unwrap().public().unwrap(),
        invitations
    );
    assert_ne!(held.receiving.public().unwrap(), invitations, "his own is another");
}

/// A newer claudia made it: whoever has their password is told so, and a code is not used up. What anybody can change in the file says nothing.
#[test]
fn a_document_of_a_kind_not_known_says_that_a_newer_claudia_is_needed() {
    let mut ana = Device::anas("newer-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    let cover = |app| claudia_core::people::Cover {
        title: "Thesis".to_owned(),
        description: String::new(),
        keywords: Vec::new(),
        app,
        created: 1,
    };
    let sets = |ana: &mut Device, app, replaces: BTreeSet<_>| {
        let change = PeopleChange::CoverSet {
            cover: cover(app),
            replaces,
        };
        let record = ana.host.signed_by_the_owner(change).unwrap();
        ana.takes(&Thing::Record(record.clone()));
    };
    let known: BTreeSet<_> = {
        let part = ana.host.signed_in().unwrap().part.as_ref().unwrap();
        let covers = part.read().records.iter();
        covers
            .filter(|(_, record)| matches!(record.change, PeopleChange::CoverSet { .. }))
            .map(|(&id, _)| id)
            .collect()
    };
    sets(&mut ana, claudia_core::people::DocumentApp::Unknown(9), known);
    let mut desktop = Device::locked("newer-desktop");
    desktop.takes_all_of(&mut ana);
    let before = desktop.host.kept_people().unwrap();
    let refused = desktop.host.sign_in(founder(THESIS).holder(), NOW);
    assert!(matches!(refused, Err(Error::MadeByNewerVersion)), "{refused:?}");
    assert_eq!(desktop.host.user(), None);
    let refused = desktop.ben_comes_in(&code);
    assert!(matches!(refused, Err(Error::MadeByNewerVersion)), "{refused:?}");
    assert_eq!(desktop.host.kept_people().unwrap(), before, "the code is not used");
}

/// Must not break: E18.9. The key risk of a code that got lost: Ben isn't confirmed yet, and hears that Carol's old code is out before the keys come that it
/// doesn't open. What he types, or had typed before a crash, isn't for whoever has that code: it waits for these keys, and isn't lost.
#[test]
fn must_not_break_what_is_typed_while_somebody_out_has_every_key_waits_for_new_ones() {
    let mut ana = Device::anas("waits-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    ana.invites("Carol", Role::Editor).unwrap();
    let mut ben = Device::locked("waits-ben");
    ben.takes_all_of(&mut ana);
    ben.ben_comes_in(&code).unwrap();
    ben.types("unfinished ").unwrap();
    let steps = |device: &Device| device.host.have().steps;
    let before = steps(&ben);
    // His claudia is killed. As it starts again, his device has heard of the new code alone.
    let who = ben.host.signed_in().map(|signed_in| crate::host::SlotHolder {
        user: signed_in.user,
        signing: Arc::clone(signed_in.signing.as_ref().unwrap()),
        own: signed_in.part.as_ref().unwrap().own(),
        ..founder(THESIS).holder()
    });
    let mut again = Device::on("waits-ben-again", ben.host.store().clone());
    let known: Vec<Vec<u8>> = kept_records(&ana);
    ana.invites("Carol", Role::Editor).unwrap();
    let new: Vec<Vec<u8>> = kept_records(&ana)
        .into_iter()
        .filter(|record| !known.contains(record))
        .collect();
    assert_eq!(new.len(), 2, "the new code, and the epoch it doesn't take part in");
    again.takes(&Thing::Record(new[0].clone()));
    again.signs_in(who.unwrap());
    assert_eq!(again.types("more "), Err(EditRefusal::NoKeysYet));
    assert_eq!(again.sets_the_page(), Err(EditRefusal::NoKeysYet));
    assert_eq!(steps(&again), before, "nothing is sealed with keys the old code opened");
    let (lines, others): (Vec<_>, Vec<_>) = ana.has().into_iter().partition(|thing| matches!(thing, Thing::Keys(_)));
    for thing in &others {
        again.takes(thing);
    }
    assert_eq!(again.text(), "", "the new keys are still on their way");
    for line in &lines {
        again.takes(line);
    }
    assert_eq!(
        again.text().trim(),
        "unfinished",
        "at once, though they change nothing about the people"
    );
    again.sets_the_page().unwrap();
    again.types("more ").unwrap();
    assert_eq!(again.text().trim(), "more unfinished");
}

/// Must not break: E18.9. The key risk of limits on lines that nothing names yet: one with Ben's keys was passed over somewhere before its record came, and he reads
/// nothing new until the devices connect the next time.
#[test]
fn must_not_break_a_line_with_keys_that_a_record_names_is_asked_for_until_it_is_here() {
    let mut ana = Device::anas("asks-ana");
    let code = ana.invites_ben(Role::Editor).unwrap();
    ana.invites("Carol", Role::Editor).unwrap();
    let mut ben = Device::locked("asks-ben");
    ben.takes_all_of(&mut ana);
    ben.ben_comes_in(&code).unwrap();
    let (caught_up, ..) = ben.host.attach_connection(ToPeer::SOME, NOW);
    ben.host.caught_up_received(caught_up, NOW);
    let (later, ..) = ben.host.attach_connection(ToPeer::SOME, NOW);
    // The seconds in which he asks, and whom.
    let asks = |ben: &mut Device, seconds: std::ops::Range<u64>| -> Vec<(u64, ConnectionKey)> {
        let mut asked = Vec::new();
        for wall_seconds in seconds {
            let output = ben.host.tick(HostNow { wall_seconds });
            for (to, event) in output.connections {
                if let ConnectionEvent::AskPeopleAnew(have) = event {
                    assert_eq!(have, ben.host.people_have().unwrap());
                    asked.push((wall_seconds, to));
                }
            }
        }
        asked
    };
    assert_eq!(asks(&mut ben, 100..200), [], "everything is here");

    ana.invites("Carol", Role::Editor).unwrap();
    let (lines, others): (Vec<_>, Vec<_>) = ana.has().into_iter().partition(|thing| matches!(thing, Thing::Keys(_)));
    for thing in &others {
        ben.takes(thing);
    }
    assert_eq!(ben.host.deadline(), Some(HostNow { wall_seconds: 103 }));
    assert_eq!(asks(&mut ben, 100..107), [(103, caught_up)]);
    // The same once more is nothing new: he goes on asking less and less often.
    for thing in &others {
        ben.takes(thing);
    }
    assert_eq!(asks(&mut ben, 107..110), [(108, caught_up)]);
    // Long after he gave up asking, the other device has caught up.
    assert_eq!(asks(&mut ben, 110..290).len(), 3);
    for thing in &others {
        ben.takes(thing);
    }
    assert_eq!(asks(&mut ben, 290..300), [], "nor does he begin again for the same");
    ben.host.caught_up_received(later, HostNow { wall_seconds: 300 });
    assert_eq!(asks(&mut ben, 300..305), [(303, caught_up), (303, later)]);
    for line in &lines {
        ben.takes(line);
    }
    assert_eq!(asks(&mut ben, 305..500), []);
    ana.types("New. ").unwrap();
    ben.takes_all_of(&mut ana);
    assert_eq!(ben.text(), ana.text());
}

/// The host is woken at the second at which it is to give keys: if it didn't then, it would be woken again and again.
#[test]
fn keys_are_given_at_the_second_they_are_due() {
    let mut ana = Device::anas("due-ana");
    ana.host.gives_keys_at = Some(NOW);
    ana.host.give_keys_if_due(HostNow {
        wall_seconds: NOW.wall_seconds - 1,
    });
    assert_eq!(ana.host.gives_keys_at, Some(NOW));
    ana.host.give_keys_if_due(NOW);
    assert_eq!(ana.host.gives_keys_at, None);
}

/// Must not break: E18.9. Somebody who is out can still be connected: Ana isn't shown where they are.
#[test]
fn must_not_break_who_is_out_is_not_shown_to_be_there() {
    let mut laptop = Device::anas("there-laptop");
    let code = laptop.invites_ben(Role::Editor).unwrap();
    let mut desktop = Device::anas("there-desktop");
    desktop.takes_all_of(&mut laptop);
    let mut ben = Device::locked("there-ben");
    ben.takes_all_of(&mut laptop);
    ben.ben_comes_in(&code).unwrap();
    laptop.takes_all_of(&mut ben);
    let (connection, ..) = laptop.host.attach_connection(ToPeer::SOME, NOW);
    let presence = PresenceBody {
        author: ben.host.user().unwrap(),
        colour: "#d6477a".to_owned(),
        branch: PresenceBranch::Main,
        windows: vec![PeerWindowPlace {
            window: 0,
            caret: Some(PresenceCaret::Start),
            selection: None,
        }],
    };
    let presence = PeerPlace::Presence {
        opening: OpeningId::from_random(0xbe2),
        number: 1,
        body: presence.encode(),
    };
    laptop.host.peer_place(connection, &presence, NOW);
    let shown = |device: &Device| (device.host.peer_people().len(), device.host.peer_window_places().len());
    assert_eq!(shown(&laptop), (1, 1));
    desktop.invites_ben(Role::Editor).unwrap();
    laptop.takes_all_of(&mut desktop);
    assert_eq!(shown(&laptop), (0, 0));
}

/// Must not break: E18.9. The key risk of giving keys unasked: Ana's laptop and her desktop change the people apart, and somebody never gets the keys of what the other began, or
/// every device gives them, again and again.
#[test]
fn must_not_break_who_was_let_in_apart_gets_all_keys_and_one_device_gives_them() {
    // Whether all give at the same time, or one is first.
    for all_at_once in [false, true] {
        let mut laptop = Device::anas(&format!("gives-laptop-{all_at_once}"));
        let carols_code = laptop.invites("Carol", Role::Editor).unwrap();
        let mut devices = vec![laptop];
        let copy = |devices: &mut Vec<Device>, name: &str| {
            let mut device = Device::locked(&format!("gives-{name}-{all_at_once}"));
            device.takes_all_of(&mut devices[0]);
            devices.push(device);
        };
        copy(&mut devices, "desktop");
        copy(&mut devices, "carol");
        // From here on the two are apart: the desktop never hears of Ben.
        let bens_code = devices[0].invites("Ben", Role::Editor).unwrap();
        copy(&mut devices, "ben");
        devices[1].signs_in(founder(THESIS).holder());
        devices[2].comes_in("Carol", &carols_code).unwrap();
        devices[3].comes_in("Ben", &bens_code).unwrap();
        let [laptop, desktop, carol, ben] = &mut devices[..] else {
            panic!("four devices")
        };
        laptop.takes_all_of(ben);
        desktop.takes_all_of(carol);
        ben.takes_all_of(laptop);
        carol.takes_all_of(desktop);
        ben.types("From Ben. ").unwrap();
        carol.types("From Carol. ").unwrap();

        for from in [0, 2, 1, 3, 0, 1, 2, 3] {
            send_all(&mut devices, from);
        }
        assert!(
            !devices[3].has_all_keys(),
            "Ben lacks those that the desktop made for Carol"
        );
        let before = devices[0].lines();
        if all_at_once {
            for device in &mut devices {
                device.waits();
            }
        } else {
            devices[2].waits();
            send_all(&mut devices, 2);
        }
        for from in [0, 1, 2, 3, 0, 1, 2, 3] {
            send_all(&mut devices, from);
            devices[from].waits();
        }
        let given = devices[0].lines() - before;
        assert!(devices.iter().all(Device::has_all_keys), "{all_at_once}");
        if all_at_once {
            assert!((1..=8).contains(&given), "{given}");
        } else {
            assert!((1..=2).contains(&given), "only by the first: {given}");
        }
        let text = devices[0].text();
        assert!(text.contains("From Ben. ") && text.contains("From Carol. "));
        assert!(devices.iter_mut().all(|device| device.text() == text));
    }
}

/// As [`pass_on`], in messages as devices send them: the people part in one, so that who came in and who confirmed them come together.
fn send_all(devices: &mut [Device], from: usize) {
    let kept = devices[from].host.kept_people().unwrap();
    let people = PeopleBytes {
        epoch_keys: kept.epoch_keys.into_iter().map(|line| line.bytes).collect(),
        records: kept.records.into_iter().map(|record| record.bytes).collect(),
        key_slots: kept.key_slots.into_iter().map(|slot| slot.bytes).collect(),
    };
    for (_, device) in devices.iter_mut().enumerate().filter(|(to, _)| *to != from) {
        let output = device.host.take_people(FROM_ANOTHER, people.clone(), NOW).unwrap();
        device.told.extend(output.windows.into_iter().map(|(_, event)| event));
    }
    pass_on(devices, from);
}

/// Everybody else gets all that `devices[from]` has.
fn pass_on(devices: &mut [Device], from: usize) {
    let things = devices[from].has();
    for (_, device) in devices.iter_mut().enumerate().filter(|(to, _)| *to != from) {
        for thing in &things {
            device.takes(thing);
        }
    }
}

/// Must not break: E18.9. A stranger filled the device with records, so that of how Ben came in was passed over. Once Ana's laptop confirmed him it is asked for, and kept however
/// many there are: else nobody could write here.
#[test]
fn must_not_break_how_a_confirmed_user_came_in_is_asked_for_and_always_kept() {
    let mut ana = Device::anas("full-ana");
    let carols_code = ana.invites("Carol", Role::Editor).unwrap();
    let mut carol = Device::locked("full-carol");
    carol.takes_all_of(&mut ana);
    carol.comes_in("Carol", &carols_code).unwrap();
    ana.takes_all_of(&mut carol);
    let code = ana.invites_ben(Role::Editor).unwrap();
    carol.takes_all_of(&mut ana);
    let signed_in = carol.host.signed_in().unwrap();
    let who = crate::host::SlotHolder {
        user: signed_in.user,
        signing: Arc::clone(signed_in.signing.as_ref().unwrap()),
        own: signed_in.part.as_ref().unwrap().own(),
        ..founder(THESIS).holder()
    };
    // Whoever has the code can come in with it as often as they like: the first 8 are kept everywhere.
    let mut carol = Device::on("full-carol-again", carol.host.store().clone());
    for number in 0..8 {
        let mut stranger = Device::locked(&format!("full-stranger-{number}"));
        stranger.takes_all_of(&mut ana);
        stranger.ben_comes_in(&code).unwrap();
        carol.takes(&Thing::Record(kept_records(&stranger).last().unwrap().clone()));
    }
    let here = kept_records(&carol).len();
    // Of a later version, so that nobody can say that they never count.
    let junk = (here..crate::host::PEOPLE_RECORDS_LIMIT).map(|number| [&[0xff][..], &number.to_be_bytes()].concat());
    let junk = PeopleBytes {
        records: junk.collect(),
        ..PeopleBytes::default()
    };
    carol.host.take_people(FROM_ANOTHER, junk, NOW).unwrap();

    let mut ben = Device::locked("full-ben");
    ben.takes_all_of(&mut ana);
    ben.ben_comes_in(&code).unwrap();
    let acceptance = Thing::Record(kept_records(&ben).last().unwrap().clone());
    let confirmed_before = kept_records(&ana);
    ana.takes_all_of(&mut ben);
    carol.signs_in(who);
    carol.takes(&acceptance);
    let has_it = |device: &Device| {
        kept_records(device)
            .into_iter()
            .map(Thing::Record)
            .any(|record| record == acceptance)
    };
    assert!(!has_it(&carol), "passed over");
    let (caught_up, ..) = carol.host.attach_connection(ToPeer::SOME, NOW);
    carol.host.caught_up_received(caught_up, NOW);
    for thing in ana.has() {
        let is_new = !matches!(&thing, Thing::Record(record) if confirmed_before.contains(record));
        if is_new && thing != acceptance {
            carol.takes(&thing);
        }
    }
    assert_eq!(carol.types("No. "), Err(EditRefusal::NoKeysYet));
    let asked = carol.host.tick(HostNow { wall_seconds: 103 }).connections;
    assert!(
        asked
            .iter()
            .any(|(to, event)| *to == caught_up && matches!(event, ConnectionEvent::AskPeopleAnew(_)))
    );
    carol.takes(&acceptance);
    assert!(has_it(&carol), "however many there are");
    carol.types("Yes. ").unwrap();
    assert_eq!(carol.others(), [listed("Ben", None), listed("Carol", None)]);
}

fn kept_records(device: &Device) -> Vec<Vec<u8>> {
    let kept = device.host.kept_people().unwrap();
    kept.records.into_iter().map(|record| record.bytes).collect()
}

/// What Ben's name and `secret` open of `kept`.
fn open_slot(kept: &claudia_core::storage::KeptPeople, secret: &str) -> KeySlotTry {
    let slots: Vec<_> = kept.key_slots.iter().map(|slot| slot.bytes.as_slice()).collect();
    open_key_slot(&slots, crate::sign_in::salt_of(THESIS), "Ben", secret).unwrap()
}

/// Between working out what to give and giving it, the keys can turn out not to be here: then nothing is said of them.
#[test]
fn no_keys_are_given_that_are_not_here_or_that_nobody_lacks() {
    let mut ana = Device::anas("gives-nothing");
    ana.invites_ben(Role::Editor).unwrap();
    let signed_in = ana.host.signed_in().unwrap();
    let (part, epochs) = (signed_in.part.as_ref().unwrap(), signed_in.epochs.as_ref().unwrap());
    let signing = signed_in.signing.as_ref().unwrap();
    let Some(EpochForWriting::Use(epoch)) = epochs.to_write.clone() else {
        panic!("Ana can write");
    };
    // Somebody who lacks them.
    let (theirs, receiving) = (SigningKeyPair::draw().unwrap(), ReceivingKeyPair::draw().unwrap());
    let keys = crate::people_records::public_keys(&theirs, &receiving).unwrap();
    let with = KeyHolders::from([(keys, EpochAccess::Everything)]);
    let share = |epoch| EpochForWriting::Share {
        epoch,
        with: with.clone(),
    };
    let gives = |does: &EpochForWriting| epochs.give(does, part, &signed_in.people, signing).unwrap().is_some();
    assert!(gives(&share(epoch)));
    assert!(!gives(&share(PeopleRecordId([7; 32]))), "its keys are not here");
    assert!(!gives(&EpochForWriting::Use(epoch)));
}
