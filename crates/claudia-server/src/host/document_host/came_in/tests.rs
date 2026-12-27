//! Several devices of one document that invite, come in, type and pass on what they have, without a connection: what each
//! keeps, and that all agree in the end.

use claudia_core::people::{InvitationState, WhyOut};
use claudia_core::replication::{AllowAll, Dot, Key, LockKind, PARAGRAPH_BREAK, Primitive, Primitives, Replica};
use claudia_core::storage::{MemoryStore, SealedLock, SealedStep};
use claudia_crypto::PasswordCost;

use super::*;
use crate::host::connections::LockEntries;
use crate::host::{EditRefusal, ListedPerson, RequestToken, TextEdit, WindowCharId, WindowEvent, WindowId};
use crate::program::{DocumentFolder, DocumentId, Settings};
use crate::sign_in::OneTimeCode;
use crate::sign_in::invitations::{come_in, invitation};
use crate::signed_in::{PASSWORD, founder, founding_author};

mod agreeing;

const THESIS: DocumentId = DocumentId::of_creating_step(Dot {
    opening: OpeningId::from_random(1),
    counter: 1,
});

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
        let folder = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-came-in-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let opened = DocumentFolder::open(&folder, folder.join("Thesis.claudia")).unwrap();
        let host = DocumentHost::open(opened, &Settings::default(), |_| Ok(MemoryStore::default())).unwrap();
        let _ = std::fs::remove_dir_all(&folder);
        let mut device = Self {
            host,
            window: None,
            told: Vec::new(),
        };
        let mut created = Replica::new(THESIS.creating_step().opening);
        let first_break = Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after: None,
            text: PARAGRAPH_BREAK.to_string(),
        }]);
        let step = created
            .create(founding_author(THESIS), 0, first_break, &AllowAll)
            .unwrap();
        device.host.receive(None, &SealedStep::seal(step), NOW).unwrap();
        device
            .host
            .take_people(None, founder(THESIS).people.clone(), NOW)
            .unwrap();
        device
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
        let new = Invitee::New {
            name: "Ben".to_owned(),
            role,
        };
        let invitee = [new, Invitee::Again("Ben".to_owned())]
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
        let kept = self.host.kept_people().unwrap();
        let came = come_in(THESIS, &kept, "Ben", code, PASSWORD, PasswordCost::cheap())?;
        self.host.take_slot_then_record(came.key_slot, came.record, NOW);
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
        let steps = self.host.replica.history().steps().iter().map(SealedStep::seal);
        let locks = self.host.replica.lock_entries().into_iter().map(SealedLock::seal);
        let records = kept.records.into_iter().map(|record| record.bytes);
        let slots = kept.key_slots.into_iter().map(|slot| slot.bytes);
        let things = steps.map(Thing::Step).chain(locks.map(Thing::Lock));
        let things = things.chain(records.map(Thing::Record));
        things.chain(slots.map(Thing::Slot)).collect()
    }

    fn takes(&mut self, thing: &Thing) {
        let people = |records, key_slots| PeopleBytes { records, key_slots };
        let output = match thing.clone() {
            Thing::Step(step) => self.host.receive(None, &step, NOW),
            Thing::Lock(entry) => {
                let entries = vec![entry];
                self.host
                    .receive_locks(None, &LockEntries { entries, floor: None }, NOW)
            }
            Thing::Record(record) => self.host.take_people(None, people(vec![record], Vec::new()), NOW),
            Thing::Slot(slot) => self.host.take_people(None, people(Vec::new(), vec![slot]), NOW),
        };
        self.told
            .extend(output.unwrap().windows.into_iter().map(|(_, event)| event));
    }

    fn takes_all_of(&mut self, other: &mut Self) {
        for thing in other.has() {
            self.takes(&thing);
        }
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
    assert!(matches!(ben.ben_comes_in(&code), Err(Error::CodeReplaced)));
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
        .replica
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
        ana.host.replica.claims(&claudia_core::replication::Branch::Main),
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
