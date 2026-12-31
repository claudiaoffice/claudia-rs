//! Who came in with a one-time code (D3195, D3208).

use super::*;
use crate::replication::{LockEntry, LockKind, Rights, Step};
use crate::storage::{SpentCode, WhySpent};

pub(super) const BEN: AuthorId = AuthorId(0xb);
const ANAS: AuthorId = ANA;

/// An invitation of `name` as `role`, whose slot holds the keys called `code`, in place of `replaces`.
pub(super) fn invited(name: &str, role: Role, code: &str, replaces: &[u8]) -> PeopleChange {
    PeopleChange::Invited {
        name: name.to_owned(),
        compared_name: name.to_lowercase(),
        role,
        user: None,
        keys: keys(code),
        key_slot: slot_of(code),
        locator: locator(code),
        replaces: replaces.iter().map(|&invitation| id(invitation)).collect(),
        opens: [].into(),
    }
}

/// A number of its own for the code called `code`, above those the records of the tests have.
fn number_of(code: &str) -> u8 {
    100 + code.strip_prefix("code ").unwrap().parse::<u8>().unwrap()
}

fn slot_of(code: &str) -> KeySlotHash {
    slot(number_of(code))
}

fn locator(code: &str) -> [u8; 32] {
    [number_of(code); 32]
}

pub(super) fn accepted(invitation: u8, user: AuthorId, whose: &str) -> PeopleChange {
    PeopleChange::Accepted {
        invitation: id(invitation),
        user,
        keys: keys(whose),
        key_slot: slot(4),
        proof: Vec::new(),
        own_entries: [].into(),
    }
}

pub(super) fn confirmed(invitation: u8, acceptance: u8) -> PeopleChange {
    PeopleChange::Confirmed {
        invitation: id(invitation),
        acceptance: id(acceptance),
        locks_until: BTreeMap::new(),
    }
}

pub(super) fn voided(invitations: &[u8]) -> PeopleChange {
    PeopleChange::Voided {
        invitations: invitations.iter().map(|&invitation| id(invitation)).collect(),
    }
}

impl Records {
    /// Ana's document, in which record 3 invites Ben as `role`, with "code 1".
    fn with_ben_invited_as(role: Role) -> Self {
        let mut records = Self::of_anas_document();
        records.add(3, "Ana", &[2], invited("Ben", role, "code 1", &[]));
        records
    }

    fn with_ben_invited() -> Self {
        Self::with_ben_invited_as(Role::Editor)
    }

    /// In which Ben came in too, by record 4.
    fn with_ben_come_in() -> Self {
        let mut records = Self::with_ben_invited();
        records.add(4, "code 1", &[3], accepted(3, BEN, "Ben"));
        records
    }

    /// The names of the users and whether they are confirmed, the owner first.
    fn names(&self) -> Vec<(String, bool)> {
        let people = self.people();
        let users = people.users();
        users.map(|(_, user)| (user.name.clone(), user.confirmed)).collect()
    }

    /// How the invitations stand that nobody was confirmed for.
    fn states(&self) -> Vec<InvitationState> {
        self.people().invited().iter().map(|person| person.state).collect()
    }

    fn why_out(&self, user: AuthorId) -> Option<WhyOut> {
        self.people().out(user).map(|(_, why)| why)
    }
}

fn names(names: &[(&str, bool)]) -> Vec<(String, bool)> {
    names.iter().map(|(name, sure)| ((*name).to_owned(), *sure)).collect()
}

#[test]
fn ben_comes_in_with_his_code_and_waits_for_the_owner_to_confirm_him() {
    let mut records = Records::with_ben_invited_as(Role::Viewer);
    assert_eq!(records.names(), names(&[("Ana", true)]));
    let people = records.people();
    let ben = &people.invited()[0];
    assert_eq!(
        (ben.name.as_str(), ben.role, ben.state),
        ("Ben", Role::Viewer, InvitationState::Open)
    );
    assert_eq!(people.code(&locator("code 1")), Some(CodeState::Open(id(3))));
    assert_eq!(people.code(&locator("code 2")), None);
    assert!(people.names_slot(slot_of("code 1")) && people.spent_slots().is_empty());
    assert_eq!(people.to_decide(), []);

    records.add(4, "code 1", &[3], accepted(3, BEN, "Ben"));
    let people = records.people();
    let ben = people.user(BEN).unwrap();
    assert_eq!((ben.role, ben.confirmed), (Role::Viewer, false));
    assert_eq!((&ben.keys, ben.key_slot), (&keys("Ben"), Some(slot(4))));
    assert_eq!(records.states(), [InvitationState::Unconfirmed]);
    assert_eq!(people.code(&locator("code 1")), Some(CodeState::Used));
    let confirm = ToDecide::Confirm {
        invitation: id(3),
        acceptance: id(4),
        user: BEN,
    };
    assert_eq!(people.to_decide(), [confirm]);
}

/// The slots that `people` have no more use for, and why.
fn spent(people: &People) -> Vec<(KeySlotHash, WhySpent)> {
    let of = |(slot, code): (&KeySlotHash, &SpentCode)| (*slot, code.why);
    people.spent_slots().iter().map(of).collect()
}

#[test]
fn once_he_is_confirmed_his_code_is_spent_and_no_new_one_is_made_for_him() {
    let mut records = Records::with_ben_come_in();
    records.add(5, "Ana", &[3], confirmed(3, 4));
    let people = records.people();
    assert_eq!(records.names(), names(&[("Ana", true), ("Ben", true)]));
    assert_eq!((records.states(), people.to_decide()), (vec![], &[][..]));
    assert_eq!(spent(&people), [(slot_of("code 1"), WhySpent::Used)]);
    assert!(!people.names_slot(slot_of("code 1")) && people.names_slot(slot(4)));
    assert_eq!(people.replaceable("ben"), None, "he is there");
    assert_eq!(people.owners_heads(), &[id(5)].into());
}

#[test]
fn what_somebody_else_signed_lets_nobody_in() {
    let mut records = Records::with_ben_invited();
    records.add(4, "Stranger", &[3], accepted(3, STRANGER, "Stranger"));
    records.add(5, "Ben", &[3], invited("Friend", Role::Editor, "code 2", &[]));
    records.add(6, "code 2", &[5], accepted(5, STRANGER, "Stranger"));
    records.add(8, "Ben", &[3], voided(&[3]));
    records.add(9, "code 1", &[3], accepted(3, BEN, "Ben"));
    records.add(10, "Ben", &[9], confirmed(3, 9));
    assert_eq!(records.names(), names(&[("Ana", true), ("Ben", false)]));
    assert_eq!(records.people().owners_heads(), &[id(3)].into(), "nobody else's");
}

#[test]
fn nobody_is_invited_as_an_owner_or_as_a_user_who_is_there() {
    let mut records = Records::with_ben_invited_as(Role::Owner);
    records.add(4, "code 1", &[3], accepted(3, BEN, "Ben"));
    records.add(5, "Ana", &[4], confirmed(3, 4));
    assert_eq!(records.names(), names(&[("Ana", true)]));
    let mut again = invited("Ben", Role::Editor, "code 1", &[]);
    if let PeopleChange::Invited { user, .. } = &mut again {
        *user = Some(BEN);
    }
    records.add(3, "Ana", &[2], again);
    assert_eq!((records.names(), records.states()), (names(&[("Ana", true)]), vec![]));
}

/// Two people used Ben's code, and Ana's device saw both before it said anything: neither counts, and a new code lets him in.
#[test]
fn a_code_used_twice_lets_nobody_in() {
    let mut records = Records::with_ben_come_in();
    records.add(5, "code 1", &[3], accepted(3, STRANGER, "Stranger"));
    assert_eq!(records.names(), names(&[("Ana", true), ("Ben", false), ("Ben", false)]));
    assert_eq!(records.people().to_decide(), [ToDecide::Void([id(3)].into())]);
    records.add(6, "Ana", &[3], voided(&[3]));
    assert_eq!(records.names(), names(&[("Ana", true)]));
    assert_eq!(records.states(), [InvitationState::UsedTwice]);
    for user in [BEN, STRANGER] {
        assert_eq!(records.why_out(user), Some(WhyOut::UsedTwice));
    }
    assert_eq!(records.people().to_decide(), []);
    let people = records.people();
    let (person, replaces) = people.replaceable("ben").unwrap();
    assert_eq!((person.name.as_str(), replaces), ("Ben", &[id(3)].into()));
    records.add(7, "Ana", &[6], invited("Ben", Role::Editor, "code 2", &[3]));
    assert_eq!(records.states(), [InvitationState::Open]);
    assert_eq!(records.people().code(&locator("code 1")), Some(CodeState::Replaced));
}

/// Once Ben is confirmed, whoever comes with his code is out, and Ana can be told.
#[test]
fn of_two_who_used_a_code_the_one_confirmed_first_counts() {
    let mut records = Records::with_ben_come_in();
    records.add(5, "Ana", &[3], confirmed(3, 4));
    assert!(!records.people().code_tried_again("Ben"));
    records.add(6, "code 1", &[3], accepted(3, STRANGER, "Stranger"));
    assert_eq!(records.names(), names(&[("Ana", true), ("Ben", true)]));
    assert_eq!(records.why_out(STRANGER), Some(WhyOut::TakenByAnother));
    assert!(records.people().code_tried_again("Ben") && !records.people().code_tried_again("Ana"));
    assert_eq!(records.people().to_decide(), []);
}

/// Ana's laptop confirmed one, her desktop the other.
#[test]
fn two_confirmed_on_two_devices_are_both_out() {
    let mut records = Records::with_ben_come_in();
    records.add(5, "code 1", &[3], accepted(3, STRANGER, "Stranger"));
    records.add(6, "Ana", &[3], confirmed(3, 4));
    records.add(7, "Ana", &[3], confirmed(3, 5));
    assert_eq!(
        (records.names(), records.states()),
        (names(&[("Ana", true)]), vec![InvitationState::UsedTwice])
    );
    assert_eq!(records.why_out(BEN), Some(WhyOut::UsedTwice));
    assert_eq!(records.people().to_decide(), []);
}

/// D3195 as the owner amended it on 2026-12-27: the most recent code counts, also against a confirmation of the older one
/// that didn't know of it.
#[test]
fn a_new_code_beats_a_confirmation_of_the_older_one() {
    let mut records = Records::with_ben_come_in();
    records.add(5, "Ana", &[3], confirmed(3, 4));
    records.add(6, "Ana", &[3], invited("Ben", Role::Viewer, "code 2", &[3]));
    assert_eq!(records.names(), names(&[("Ana", true)]));
    assert_eq!(records.why_out(BEN), Some(WhyOut::Replaced));
    assert_eq!(spent(&records.people()), [(slot_of("code 1"), WhySpent::Replaced)]);
    records.add(7, "code 2", &[6], accepted(6, STRANGER, "Ben again"));
    records.add(8, "Ana", &[6], confirmed(6, 7));
    assert_eq!(records.names(), names(&[("Ana", true), ("Ben", true)]));
    assert_eq!(records.people().user(STRANGER).unwrap().role, Role::Viewer);
}

/// Two devices of Ana that hadn't met each invited Ben. Whichever code he uses lets him in; the other then lets nobody in, also
/// if the first invitation is void later.
#[test]
fn of_two_invitations_made_at_once_one_lets_somebody_in() {
    let mut records = Records::with_ben_invited();
    records.add(13, "Ana", &[2], invited("ben", Role::Editor, "code 2", &[]));
    assert_eq!(records.states(), [InvitationState::Open]);
    records.add(4, "code 1", &[3], accepted(3, BEN, "Ben"));
    records.add(14, "code 2", &[13], accepted(13, STRANGER, "Stranger"));
    assert_eq!(records.people().to_decide(), [ToDecide::Void([id(3), id(13)].into())]);
    records.add(5, "Ana", &[3], confirmed(3, 4));
    assert_eq!(records.names(), names(&[("Ana", true), ("Ben", true)]));
    assert_eq!(records.people().spent_slots().len(), 2);
    records.add(6, "Ana", &[3, 13], voided(&[3]));
    assert_eq!(
        (records.names(), records.states()),
        (names(&[("Ana", true)]), vec![InvitationState::UsedTwice])
    );
    assert_eq!(records.people().to_decide(), [], "nobody is let in after all");
    let people = records.people();
    assert_eq!(people.replaceable("ben").unwrap().1, &[id(3), id(13)].into());
}

/// An acceptance passed over here, as a device keeps only so many, changes nothing about who was confirmed.
#[test]
fn a_confirmation_counts_against_the_others_also_without_the_record_it_names() {
    let mut records = Records::with_ben_invited();
    records.add(5, "code 1", &[3], accepted(3, STRANGER, "Stranger"));
    records.add(6, "Ana", &[3], confirmed(3, 4));
    assert_eq!(records.names(), names(&[("Ana", true)]));
    assert_eq!(records.people().to_decide(), []);
    assert_eq!(records.people().lacking_acceptances(), &[id(4)].into());
    records.add(4, "code 1", &[3], accepted(3, BEN, "Ben"));
    assert_eq!(records.names(), names(&[("Ana", true), ("Ben", true)]));
    assert_eq!(records.people().lacking_acceptances(), &[].into());
}

#[test]
fn only_so_many_records_of_who_has_a_code_are_kept_beyond_the_limit() {
    let mut records = Records::with_ben_invited();
    let code = &keys("code 1").signing;
    for number in 20..28 {
        assert!(records.people().keeps_what_is_signed_with(code), "{number}");
        records.add(number, "code 1", &[3], accepted(3, AuthorId(number.into()), "Stranger"));
    }
    assert!(!records.people().keeps_what_is_signed_with(code));
}

/// Nobody comes in under the owner's id, or under that of another who came in.
#[test]
fn an_id_is_the_owners_and_nobody_tells_two_under_one_apart() {
    let mut records = Records::with_ben_come_in();
    records.add(5, "Ana", &[3], invited("Carol", Role::Editor, "code 2", &[]));
    records.add(6, "code 2", &[5], accepted(5, ANAS, "Carol"));
    assert_eq!(records.people().user(ANA).unwrap().name, "Ana");
    records.add(6, "code 2", &[5], accepted(5, BEN, "Carol"));
    assert_eq!(records.people().user(BEN), None);
    records.add(7, "Ana", &[5], confirmed(3, 4));
    assert_eq!(records.people().user(BEN).unwrap().name, "Ben");
}

#[test]
fn users_come_in_the_order_of_their_names_the_owner_first() {
    let mut records = Records::with_ben_invited();
    records.add(4, "code 1", &[3], accepted(3, AuthorId(9), "Ben"));
    records.add(5, "Ana", &[3], invited("Aaron", Role::Editor, "code 2", &[]));
    records.add(6, "code 2", &[5], accepted(5, AuthorId(12), "Aaron"));
    let people = records.people();
    let order: Vec<_> = people.users().map(|(_, user)| user.name.as_str()).collect();
    assert_eq!(order, ["Ana", "Aaron", "Ben"]);
}

/// A step and a claim, number `counter` of an opening, by `author`.
fn made_by(author: AuthorId, counter: u64) -> (Step<()>, LockEntry) {
    let id = Dot {
        opening: OpeningId::from_random(5),
        counter,
    };
    let step = Step {
        id,
        author,
        time: 0,
        parents: Vec::new(),
        branch: id,
        undoes: None,
        lamport: 1,
        payload: (),
    };
    let entry = LockEntry {
        id,
        author,
        time: 0,
        parents: Vec::new(),
        lamport: 1,
        kind: LockKind::Claim { holds: Vec::new() },
    };
    (step, entry)
}

/// Must not break: E18.14. The key risk of roles: somebody who may only look, isn't confirmed, is out or is a stranger writes,
/// or Ana can't.
#[test]
fn must_not_break_only_confirmed_owners_and_editors_write() {
    let may = |records: &Records, own, author| {
        let people = records.people();
        let writers = Writers::new(&people, own);
        let (step, entry) = made_by(author, 1);
        let (steps, locks) = (writers.allows(&step), Rights::<()>::allows_lock(&writers, &entry));
        assert_eq!(steps, locks);
        assert_eq!(steps, writers.may_write(author));
        steps
    };
    let mut records = Records::with_ben_come_in();
    assert!(may(&records, None, ANA) && may(&records, Some(BEN), ANA));
    assert!(!may(&records, None, STRANGER) && !may(&records, Some(STRANGER), STRANGER));
    // On his own device from the start, on others once he is confirmed.
    assert!(!may(&records, Some(ANA), BEN) && may(&records, Some(BEN), BEN));
    records.add(5, "Ana", &[3], confirmed(3, 4));
    assert!(may(&records, Some(ANA), BEN) && may(&records, None, BEN));
    records.add(6, "Ana", &[5], voided(&[3]));
    assert!(!may(&records, Some(ANA), BEN) && may(&records, Some(BEN), BEN));
    let mut records = Records::with_ben_invited_as(Role::Viewer);
    records.add(4, "code 1", &[3], accepted(3, BEN, "Ben"));
    records.add(5, "Ana", &[3], confirmed(3, 4));
    assert!(!may(&records, None, BEN) && !may(&records, Some(BEN), BEN));
}

/// The claims Ben made before he was confirmed never held anybody up, and don't begin to.
#[test]
fn claims_from_before_the_confirmation_do_not_count() {
    let mut records = Records::with_ben_come_in();
    let until = |counter| PeopleChange::Confirmed {
        invitation: id(3),
        acceptance: id(4),
        locks_until: [(OpeningId::from_random(5), counter)].into(),
    };
    records.add(5, "Ana", &[3], until(2));
    // Another device of Ana's had seen fewer of them.
    records.add(6, "Ana", &[3], until(1));
    let people = records.people();
    let writers = Writers::new(&people, Some(BEN));
    let counts = |counter| {
        let (step, entry) = made_by(BEN, counter);
        assert!(writers.allows(&step), "what he wrote does");
        Rights::<()>::allows_lock(&writers, &entry)
    };
    assert_eq!([1, 2, 3].map(counts), [false, false, true]);
}

#[test]
fn records_of_coming_in_read_back_and_name_nobody() {
    let mut records = Records::with_ben_come_in();
    records.add(5, "Ana", &[4], confirmed(3, 4));
    records.add(6, "Ana", &[2, 5], voided(&[3]));
    for record in records.0.values() {
        assert_eq!(PeopleRecord::of_bytes(&record.to_bytes()).as_ref(), Some(record));
    }
    let printed = format!("{:?} {:?}", records.people(), records.0.values().collect::<Vec<_>>());
    for said in ["Invited", "Accepted", "Confirmed", "Voided", "UsedTwice"] {
        assert!(printed.contains(said), "{printed}");
    }
    assert!(!printed.contains("Ben") && !printed.contains("ben"), "{printed}");
    let printed = format!("{:?}", records.people().invited());
    assert!(
        printed.contains("InvitedPerson") && !printed.contains("Ben"),
        "{printed}"
    );
}

/// What a device keeps the number of slots by (D3194): those the records ever named, and those still of use.
#[test]
fn slots_are_counted_as_ever_named_and_as_of_use() {
    let mut records = Records::of_anas_document();
    assert_eq!(records.people().slots_named(), (1, 1), "Ana's");
    records.add(3, "Ana", &[2], invited("Ben", Role::Editor, "code 1", &[]));
    assert_eq!(records.people().slots_named(), (2, 2));
    records.add(4, "code 1", &[3], accepted(3, BEN, "Ben"));
    assert_eq!(records.people().slots_named(), (3, 3));
    records.add(5, "Ana", &[3], confirmed(3, 4));
    assert_eq!(records.people().slots_named(), (3, 2), "the code's is spent");
    records.add(6, "Ana", &[5], invited("Ben", Role::Editor, "code 2", &[3]));
    assert_eq!(
        records.people().slots_named(),
        (4, 3),
        "Ana's, that of Ben who is out, and the new code's"
    );
}

#[test]
fn everybody_whose_steps_count_is_told_with_their_locks() {
    let mut records = Records::with_ben_come_in();
    let opening = OpeningId::from_random(5);
    let all = |records: &Records, own| Writers::new(&records.people(), own).all();
    assert_eq!(all(&records, None), [(ANA, BTreeMap::new())].into());
    assert_eq!(all(&records, Some(BEN)).keys().copied().collect::<Vec<_>>(), [ANA, BEN]);
    let change = PeopleChange::Confirmed {
        invitation: id(3),
        acceptance: id(4),
        locks_until: [(opening, 2)].into(),
    };
    records.add(5, "Ana", &[3], change);
    let bens = BTreeMap::from([(opening, 2)]);
    assert_eq!(all(&records, None), [(ANA, BTreeMap::new()), (BEN, bens)].into());
}

/// What anybody might do with two codes for Ben and one for Carol, by records numbered from 3: those of the owner build on what
/// her devices knew, so on the invitation they are about.
fn anything_said() -> impl Strategy<Value = Vec<(u8, PeopleRecord)>> {
    let said = (0..5_u8, 0..8_u8, 0..8_u8, 0..4_u64);
    proptest::collection::vec(said, 1..12).prop_map(|said| {
        let mut records: Vec<(u8, PeopleRecord)> = Vec::new();
        let mut invitations: Vec<(u8, String)> = Vec::new();
        let mut acceptances: Vec<(u8, u8)> = Vec::new();
        for (number, (kind, one, other, user)) in (3_u8..).zip(said) {
            let pick = |of: usize, by: u8| (of > 0).then(|| usize::from(by) % of.max(1));
            let (signer, knew, change) = match (kind, pick(invitations.len(), one), pick(acceptances.len(), other)) {
                (1, Some(at), _) => {
                    let (invitation, code) = invitations[at].clone();
                    acceptances.push((invitation, number));
                    let whose = format!("user {user}");
                    (code, invitation, accepted(invitation, AuthorId(0x10 + user), &whose))
                }
                (2, _, Some(at)) => {
                    let (invitation, acceptance) = acceptances[at];
                    ("Ana".to_owned(), invitation, confirmed(invitation, acceptance))
                }
                (3, Some(at), _) => ("Ana".to_owned(), invitations[at].0, voided(&[invitations[at].0])),
                (4, Some(at), _) => {
                    let (replaced, code) = (invitations[at].0, format!("code {number}"));
                    invitations.push((number, code.clone()));
                    let change = invited("Ben", Role::Editor, &code, &[replaced]);
                    ("Ana".to_owned(), replaced, change)
                }
                _ => {
                    let code = format!("code {number}");
                    invitations.push((number, code.clone()));
                    let name = if one < 6 { "Ben" } else { "Carol" };
                    ("Ana".to_owned(), 2, invited(name, Role::Editor, &code, &[]))
                }
            };
            let record = PeopleRecord {
                signer: keys(&signer).signing,
                knew: [id(knew)].into(),
                change,
            };
            records.push((number, record));
        }
        records
    })
}

proptest! {
    /// Must not break: E18.14. The key risk of one list on every device: whoever is out comes in again as another record
    /// arrives, or a slot that was dropped is needed after all. In whatever order they come, both only ever grow; and of those
    /// under one name at most one is a confirmed user.
    #[test]
    fn must_not_break_whoever_is_out_stays_out(records in anything_said(), order in any::<proptest::sample::Index>()) {
        let mut came = Records::of_anas_document();
        let from = order.index(records.len());
        let (mut out, mut spent) = (BTreeSet::new(), BTreeSet::new());
        for (number, record) in records[from..].iter().chain(records[..from].iter().rev()) {
            came.0.insert(id(*number), record.clone());
            let people = came.people();
            prop_assert_eq!(people.user(ANA).map(|user| user.role), Some(Role::Owner));
            for user in 0..4 {
                let user = AuthorId(0x10 + user);
                // The same person may come in with another code.
                let codes = came.0.values().filter(|record| {
                    matches!(&record.change, PeopleChange::Accepted { user: by, .. } if *by == user)
                });
                if out.contains(&user) && codes.count() == 1 {
                    prop_assert!(people.user(user).is_none(), "{user:?} is in again");
                }
                if people.out(user).is_some() {
                    out.insert(user);
                }
            }
            let now_spent: BTreeSet<_> = people.spent_slots().keys().copied().collect();
            prop_assert!(spent.is_subset(&now_spent), "a dropped slot is needed again");
            prop_assert!(now_spent.iter().all(|slot| !people.names_slot(*slot)));
            spent = now_spent;
            for name in ["Ben", "Carol"] {
                let there = people.users().filter(|(_, user)| user.name == name && user.confirmed);
                prop_assert!(there.count() <= 1);
            }
        }
        // Once an owner's device said what it has to, nothing is left to be said.
        let decided = came.people().to_decide().to_vec();
        for (number, decide) in (100..).zip(decided) {
            let change = match decide {
                ToDecide::Confirm { invitation, acceptance, .. } => PeopleChange::Confirmed {
                    invitation,
                    acceptance,
                    locks_until: BTreeMap::new(),
                },
                ToDecide::Void(invitations) => PeopleChange::Voided { invitations },
            };
            came.add(number, "Ana", &[2], change);
        }
        let people = came.people();
        prop_assert_eq!(people.to_decide(), []);
    }
}
