//! Which epochs there are, who has their keys, and with which one a device writes (D3193, D3260, D3264).

use std::collections::BTreeSet;

use crate::storage::EpochKeysHash;

use super::came_in::{BEN, accepted, confirmed, invited, voided};
use super::*;

mod devices;

const CAROL: AuthorId = AuthorId(0xca);
const ALL: EpochAccess = EpochAccess::Everything;
const LOOKS: EpochAccess = EpochAccess::PeopleAndView;

fn ids(numbers: &[u8]) -> BTreeSet<PeopleRecordId> {
    numbers.iter().map(|&number| id(number)).collect()
}

fn begun(follows: &[u8]) -> PeopleChange {
    PeopleChange::EpochBegun {
        follows: ids(follows),
        key_hashes: [[7; 32]; 4],
        access_key_hash: [8; 32],
        keys: EpochKeysHash([9; 32]),
        marks: [1; 32],
    }
}

fn shared(epoch: u8) -> PeopleChange {
    PeopleChange::EpochShared {
        epoch: id(epoch),
        keys: EpochKeysHash([9; 32]),
        marks: [1; 32],
    }
}

fn holders(holders: &[(&str, EpochAccess)]) -> KeyHolders {
    holders.iter().map(|(whose, access)| (keys(whose), *access)).collect()
}

fn uses(epoch: u8) -> EpochForWriting {
    EpochForWriting::Use(id(epoch))
}

fn begins(follows: &[u8]) -> EpochForWriting {
    EpochForWriting::Begin(ids(follows))
}

fn shares(epoch: u8, with: &[(&str, EpochAccess)]) -> EpochForWriting {
    EpochForWriting::Share {
        epoch: id(epoch),
        with: holders(with),
    }
}

impl Records {
    fn epochs(&self) -> Epochs {
        Epochs::of(&self.people(), &self.0).unwrap()
    }

    /// What `writer` does to write, with the keys of the epochs `held`.
    fn writing(&self, writer: AuthorId, held: &[u8]) -> EpochForWriting {
        self.epochs().for_writing(writer, &ids(held)).unwrap()
    }

    /// Whether `writer` can't write for now.
    fn cannot_write(&self, writer: AuthorId, held: &[u8]) -> bool {
        self.epochs().for_writing(writer, &ids(held)).is_none()
    }

    /// What `writer`, with the keys of the epochs `held`, does so that everybody can read.
    fn giving(&self, writer: AuthorId, held: &[u8]) -> Option<EpochForWriting> {
        self.epochs().to_give(writer, &ids(held))
    }

    fn holders_of(&self, epoch: u8) -> KeyHolders {
        self.epochs().get(id(epoch)).unwrap().holders.clone()
    }

    /// Ana's document, whose first epoch is 3.
    fn with_an_epoch() -> Self {
        let mut records = Self::of_anas_document();
        records.add(3, "Ana", &[2], begun(&[]));
        records
    }

    /// In which record 4 invites Ben as `role`, 5 is him, coming in, and 6 confirms him.
    fn with_ben(role: Role) -> Self {
        let mut records = Self::with_an_epoch();
        records.add(4, "Ana", &[3], invited("Ben", role, "code 1", &[]));
        records.add(5, "code 1", &[4], accepted(4, BEN, "Ben"));
        records.add(6, "Ana", &[4], confirmed(4, 5));
        records
    }

    /// In which epoch 7 has the keys of Ana and Ben.
    fn with_bens_epoch(role: Role) -> Self {
        let mut records = Self::with_ben(role);
        records.add(7, "Ana", &[6], begun(&[3]));
        records
    }

    /// In which 8 invites Carol, 9 is her, coming in, 10 confirms her, and epoch 11 has the keys of all three.
    fn with_carol() -> Self {
        let mut records = Self::with_bens_epoch(Role::Editor);
        records.add(8, "Ana", &[7], invited("Carol", Role::Editor, "code 2", &[]));
        records.add(9, "code 2", &[8], accepted(8, CAROL, "Carol"));
        records.add(10, "Ana", &[8], confirmed(8, 9));
        records.add(11, "Ana", &[10], begun(&[7]));
        records
    }
}

#[test]
fn the_owner_begins_the_first_epoch_and_writes_with_it() {
    let mut records = Records::of_anas_document();
    assert_eq!(records.writing(ANA, &[]), begins(&[]));
    records.add(3, "Ana", &[2], begun(&[]));
    assert_eq!(records.holders_of(3), holders(&[("Ana", ALL)]));
    assert_eq!(records.writing(ANA, &[3]), uses(3));
    let epochs = records.epochs();
    let begun: Vec<_> = epochs.iter().map(|(id, epoch)| (id, epoch.key_hashes)).collect();
    assert_eq!(begun, [(id(3), [[7; 32]; 4])]);
    assert_eq!(epochs.get(id(2)), None);
    assert!(records.cannot_write(STRANGER, &[3]));
}

#[test]
fn an_invitation_gets_the_keys_of_the_epoch_that_is_there() {
    let mut records = Records::with_an_epoch();
    records.add(4, "Ana", &[3], invited("Ben", Role::Viewer, "code 1", &[]));
    assert_eq!(records.writing(ANA, &[3]), shares(3, &[("code 1", LOOKS)]));
    records.add(5, "Ana", &[4], shared(3));
    assert_eq!(records.holders_of(3), holders(&[("Ana", ALL), ("code 1", LOOKS)]));
    assert_eq!(records.writing(ANA, &[3]), uses(3));
}

#[test]
fn whoever_came_in_writes_at_once_but_begins_no_epoch_before_they_are_confirmed() {
    let mut records = Records::with_an_epoch();
    records.add(4, "Ana", &[3], invited("Ben", Role::Editor, "code 1", &[]));
    records.add(6, "code 1", &[4], accepted(4, BEN, "Ben"));
    assert_eq!(
        records.writing(BEN, &[3]),
        uses(3),
        "it only lacks the keys of his own code, as far as is said here"
    );
    records.add(5, "Ana", &[4], shared(3));
    assert_eq!(
        records.epochs().key_holders(),
        &holders(&[("Ana", ALL), ("code 1", ALL)])
    );
    assert_eq!(records.writing(BEN, &[3]), uses(3));
    assert!(records.cannot_write(BEN, &[]), "he begins none");

    records.add(8, "Ben", &[5], begun(&[3]));
    assert_eq!(records.epochs().get(id(8)), None);
}

/// Otherwise whoever has the code and an old copy could go on reading.
#[test]
fn a_confirmation_ends_the_epoch_that_the_code_opens() {
    let mut records = Records::with_ben(Role::Editor);
    records.add(20, "Ana", &[4], shared(3));
    assert_eq!(records.writing(ANA, &[3]), begins(&[3]));
    assert_eq!(
        records.writing(BEN, &[3]),
        begins(&[3]),
        "an editor's device does it too"
    );
    records.add(7, "Ben", &[6, 20], begun(&[3]));
    assert_eq!(records.holders_of(7), holders(&[("Ana", ALL), ("Ben", ALL)]));
    assert_eq!(
        (records.writing(ANA, &[7]), records.writing(ANA, &[3])),
        (uses(7), begins(&[3]))
    );
}

#[test]
fn who_may_only_look_gets_their_two_keys_and_begins_nothing() {
    let mut records = Records::with_bens_epoch(Role::Viewer);
    assert_eq!(records.holders_of(7), holders(&[("Ana", ALL), ("Ben", LOOKS)]));
    assert!(records.cannot_write(BEN, &[7]));
    records.add(8, "Ben", &[7], begun(&[7]));
    records.add(9, "Ben", &[7], shared(3));
    assert_eq!(records.epochs().get(id(8)), None);
    assert_eq!(records.holders_of(3), holders(&[("Ana", ALL)]));
}

/// The example of D3260: one of Ana's devices put Ben out while another confirmed Dave.
#[test]
fn when_two_devices_change_the_people_at_once_an_editors_device_begins_the_epoch_that_fits() {
    let mut records = Records::with_carol();
    records.add(12, "Ana", &[11], invited("Dave", Role::Editor, "code 3", &[]));
    records.add(13, "code 3", &[12], accepted(12, AuthorId(0xd), "Dave"));
    records.add(20, "Ana", &[12], confirmed(12, 13));
    records.add(21, "Ana", &[20], begun(&[11]));
    records.add(30, "Ana", &[12], invited("Ben", Role::Editor, "code 4", &[4]));
    records.add(31, "Ana", &[30], begun(&[11]));
    assert!(records.holders_of(21).contains_key(&keys("Ben")));
    assert!(!records.holders_of(31).contains_key(&keys("Dave")));
    assert_eq!(records.writing(CAROL, &[11, 21, 31]), begins(&[21, 31]));
    records.add(40, "Carol", &[21, 31], begun(&[21, 31]));
    let everybody = holders(&[("Ana", ALL), ("Carol", ALL), ("Dave", ALL), ("code 4", ALL)]);
    assert_eq!(records.holders_of(40), everybody);
    assert_eq!(records.writing(ANA, &[40]), uses(40));
}

#[test]
fn of_two_epochs_begun_at_once_everybody_uses_the_one_with_the_lower_id() {
    let mut records = Records::with_ben(Role::Editor);
    records.add(9, "Ana", &[6], begun(&[3]));
    records.add(8, "Ben", &[6], begun(&[3]));
    assert_eq!(records.writing(ANA, &[3, 8, 9]), uses(8));
    assert_eq!(records.writing(BEN, &[3, 8, 9]), uses(8));
    // Whoever has the keys of only one uses it: the other may have been begun to hold everybody up.
    assert_eq!(records.writing(BEN, &[3, 9]), uses(9));
    assert_eq!(records.epochs().to_follow(&ids(&[3, 8, 9])), ids(&[8, 9]));
    assert_eq!(records.epochs().to_follow(&ids(&[3, 99])), ids(&[3]));
}

#[test]
fn an_epoch_that_follows_another_comes_before_it_whatever_their_ids() {
    let mut records = Records::with_bens_epoch(Role::Editor);
    records.add(9, "Ana", &[7], begun(&[7]));
    records.add(10, "Ana", &[9], begun(&[9]));
    assert_eq!(records.writing(ANA, &[3, 7, 9, 10]), uses(10));
    assert_eq!(
        records.writing(ANA, &[7, 10]),
        uses(10),
        "also when it does so by another"
    );
    assert_eq!(records.epochs().to_follow(&ids(&[3, 7, 10])), ids(&[10]));
}

/// Carol, by one pair of keys, first may edit, then only look, then edit again. The first epoch has the right people once
/// more, but Ben, who is out, can open it with the keys of the one after it.
#[test]
fn an_epoch_whose_keys_somebody_has_who_is_out_is_not_used_again() {
    let mut records = Records::with_an_epoch();
    records.add(4, "Ana", &[3], invited("Carol", Role::Editor, "code 1", &[]));
    records.add(5, "code 1", &[4], accepted(4, CAROL, "Carol"));
    records.add(6, "Ana", &[4], confirmed(4, 5));
    records.add(7, "Ana", &[6], begun(&[3]));
    records.add(10, "Ana", &[7], invited("Carol", Role::Viewer, "code 2", &[4]));
    records.add(11, "code 2", &[10], accepted(10, CAROL, "Carol"));
    records.add(12, "Ana", &[10], confirmed(10, 11));
    records.add(13, "Ana", &[12], invited("Ben", Role::Editor, "code 3", &[]));
    records.add(14, "Ana", &[13], begun(&[7]));
    records.add(15, "Ana", &[14], voided(&[13]));
    records.add(20, "Ana", &[15], invited("Carol", Role::Editor, "code 4", &[10]));
    records.add(21, "code 4", &[20], accepted(20, CAROL, "Carol"));
    records.add(22, "Ana", &[20], confirmed(20, 21));
    let today = holders(&[("Ana", ALL), ("Carol", ALL)]);
    assert_eq!(
        (records.epochs().key_holders(), &records.holders_of(7)),
        (&today, &today)
    );
    assert_eq!(records.writing(ANA, &[7, 14]), begins(&[14]));

    // Without the one Ben has keys of, nothing speaks against it.
    records.0.remove(&id(14));
    records.0.get_mut(&id(15)).unwrap().knew = ids(&[13]);
    assert_eq!(records.writing(ANA, &[7]), uses(7));
}

/// Otherwise whoever is new couldn't read what was written with the later epoch.
#[test]
fn of_several_epochs_that_lack_somebody_the_newest_is_shared() {
    let mut records = Records::with_bens_epoch(Role::Editor);
    records.add(8, "Ana", &[7], invited("Carol", Role::Editor, "code 2", &[]));
    assert_eq!(records.writing(ANA, &[3, 7]), shares(7, &[("code 2", ALL)]));
}

#[test]
fn when_two_epochs_begun_at_once_lack_somebody_a_new_one_follows_both() {
    let mut records = Records::with_ben(Role::Editor);
    records.add(20, "Ana", &[6], begun(&[3]));
    records.add(21, "Ben", &[6], begun(&[3]));
    records.add(22, "Ana", &[20], invited("Carol", Role::Editor, "code 2", &[]));
    assert_eq!(records.writing(ANA, &[3, 20, 21]), begins(&[20, 21]));
    // Whoever knows of one shares it; that the other lacks somebody shows once it comes.
    assert_eq!(records.writing(ANA, &[3, 20]), shares(20, &[("code 2", ALL)]));
    records.add(23, "Ana", &[22], shared(20));
    let epochs = records.epochs();
    assert_eq!(epochs.lacking(id(21)), holders(&[("code 2", ALL)]));
    assert_eq!(
        (epochs.lacking(id(20)), epochs.lacking(id(99))),
        (holders(&[]), holders(&[]))
    );
}

/// Must not break: E18.9. Ana's laptop puts Ben out, and Carol writes with the epoch begun then. Ana's desktop, not knowing, confirms
/// Dave. Dave's device begins a third epoch, and everybody writes with it: nobody would ever give him Carol's.
#[test]
fn must_not_break_who_came_in_apart_gets_to_read_what_was_written_with_another_epoch() {
    let mut records = Records::with_carol();
    records.add(12, "Ana", &[11], invited("Dave", Role::Editor, "code 3", &[]));
    records.add(13, "code 3", &[12], accepted(12, AuthorId(0xd), "Dave"));
    records.add(20, "Ana", &[12], confirmed(12, 13));
    records.add(21, "Ana", &[20], begun(&[11]));
    records.add(30, "Ana", &[12], invited("Ben", Role::Editor, "code 4", &[4]));
    records.add(31, "Ana", &[30], begun(&[11]));
    let dave = AuthorId(0xd);
    assert_eq!(records.writing(dave, &[11, 21]), begins(&[21]));
    records.add(40, "Dave", &[21, 31], begun(&[21]));
    assert_eq!(records.writing(CAROL, &[11, 31, 40]), uses(40));
    // Whoever has the code Dave used can open the epoch of Ana's laptop, so its keys are not given on as they are.
    assert_eq!(records.giving(CAROL, &[11, 31, 40]), Some(begins(&[31, 40])));
    assert_eq!(records.giving(dave, &[11, 21, 40]), None, "he doesn't have it");
    records.add(41, "Carol", &[21, 31], begun(&[31, 40]));
    assert_eq!(records.giving(CAROL, &[11, 31, 40, 41]), None);
}

/// An epoch begun apart that only lacks somebody is given on, though there is another to write with.
#[test]
fn an_epoch_that_only_lacks_somebody_is_shared_with_them_though_another_is_in_use() {
    let mut records = Records::with_ben(Role::Editor);
    records.add(20, "Ana", &[6], begun(&[3]));
    records.add(21, "Ben", &[6], begun(&[3]));
    records.add(22, "Ana", &[20], invited("Carol", Role::Editor, "code 2", &[]));
    records.add(23, "Ana", &[22], shared(20));
    assert_eq!(records.writing(BEN, &[3, 20, 21]), uses(20));
    assert_eq!(records.giving(BEN, &[3, 20, 21]), Some(shares(21, &[("code 2", ALL)])));
    records.add(24, "Ben", &[23], shared(21));
    assert_eq!(records.giving(BEN, &[3, 20, 21]), None);
}

/// The other way round: what lacks somebody can be read by who is out, so that nobody new gets its keys. One that follows it
/// is begun, though there is one to write with.
#[test]
fn an_epoch_that_who_is_out_can_read_is_followed_by_one_for_who_lacks_it() {
    let mut records = Records::with_bens_epoch(Role::Editor);
    records.add(8, "Ana", &[7], voided(&[4]));
    records.add(9, "Ana", &[8], invited("Carol", Role::Editor, "code 2", &[]));
    records.add(10, "Ana", &[9], begun(&[]));
    assert_eq!(records.writing(ANA, &[3, 7, 10]), uses(10));
    assert_eq!(records.giving(ANA, &[3, 7, 10]), Some(begins(&[7, 10])));
    records.add(11, "Ana", &[10], begun(&[7, 10]));
    assert_eq!(records.giving(ANA, &[3, 7, 10, 11]), None);
}

#[test]
fn only_who_is_confirmed_and_may_edit_gives_keys() {
    let mut records = Records::with_an_epoch();
    records.add(4, "Ana", &[3], invited("Ben", Role::Editor, "code 1", &[]));
    records.add(5, "code 1", &[4], accepted(4, BEN, "Ben"));
    assert_eq!(records.giving(BEN, &[3]), None, "not confirmed");
    assert_eq!(records.giving(STRANGER, &[3]), None);
    assert_eq!(records.giving(ANA, &[3]), Some(shares(3, &[("code 1", ALL)])));
    let mut records = Records::with_bens_epoch(Role::Viewer);
    records.add(8, "Ana", &[7], invited("Carol", Role::Editor, "code 2", &[]));
    assert_eq!(records.giving(BEN, &[7]), None, "he only looks");
    let mut records = Records::with_ben(Role::Editor);
    records.0.remove(&id(5));
    assert_eq!(records.giving(ANA, &[3]), None, "a record is missing");
}

/// Everybody whom an epoch lacks gets its keys later. But one that somebody can read who is out would give them the words.
#[test]
fn who_is_not_confirmed_writes_unless_somebody_who_is_out_could_read_it() {
    let mut records = Records::with_bens_epoch(Role::Editor);
    records.add(8, "Ana", &[7], invited("Carol", Role::Editor, "code 2", &[]));
    records.add(9, "code 2", &[8], accepted(8, CAROL, "Carol"));
    records.add(10, "Ana", &[8], invited("Dave", Role::Editor, "code 3", &[]));
    assert_eq!(records.writing(CAROL, &[3, 7]), uses(7));
    let safe = |records: &Records, held: &[u8]| records.epochs().newest_safe(&ids(held));
    assert_eq!(safe(&records, &[3, 7]), Some(id(7)));
    assert_eq!(safe(&records, &[3]), Some(id(3)));
    assert_eq!(safe(&records, &[]), None);
    records.add(11, "Ana", &[10], voided(&[4]));
    assert!(records.cannot_write(CAROL, &[3, 7]));
    assert_eq!(safe(&records, &[7]), None, "nor say where she is");
}

#[test]
fn who_may_edit_now_gets_the_two_keys_they_lacked() {
    let mut records = Records::with_bens_epoch(Role::Viewer);
    records.add(10, "Ana", &[7], invited("Ben", Role::Editor, "code 2", &[4]));
    records.add(11, "code 2", &[10], accepted(10, BEN, "Ben"));
    records.add(12, "Ana", &[10], confirmed(10, 11));
    assert_eq!(records.writing(ANA, &[3, 7]), shares(7, &[("Ben", ALL)]));
    records.add(13, "Ana", &[12], shared(7));
    assert_eq!(records.holders_of(7), holders(&[("Ana", ALL), ("Ben", ALL)]));
}

/// Ben is out, and his claudia goes on signing records that build on what was when he was in.
#[test]
fn who_is_out_has_no_hand_in_the_epochs_begun_since() {
    let mut records = Records::with_carol();
    records.add(12, "Ana", &[11], invited("Ben", Role::Editor, "code 3", &[4]));
    records.add(13, "Ana", &[12], begun(&[11]));
    let before = records.epochs();
    assert_eq!(records.writing(CAROL, &[11, 13]), uses(13));

    records.add(50, "Ben", &[11], shared(13));
    records.add(51, "Ben", &[11], begun(&[13]));
    records.add(52, "Ben", &[13], begun(&[13]));
    let after = records.epochs();
    assert_eq!(after.get(id(13)), before.get(id(13)));
    assert_eq!(after.get(id(52)), None);
    assert_eq!(records.writing(CAROL, &[11, 13, 51]), uses(13));
    assert_eq!(after.to_follow(&ids(&[11, 13, 51])), ids(&[13, 51]));
}

#[test]
fn only_records_that_build_on_the_newest_of_the_owner_begin_or_share_an_epoch() {
    let mut records = Records::with_ben(Role::Editor);
    records.add(20, "Ben", &[4, 6], begun(&[]));
    records.add(21, "Ben", &[5, 6], begun(&[]));
    records.add(22, "Ben", &[], begun(&[]));
    records.add(23, "Stranger", &[6], begun(&[]));
    records.add(24, "Stranger", &[6], shared(3));
    records.add(25, "Ben", &[6], shared(2));
    for no_epoch in [2, 20, 21, 22, 23] {
        assert_eq!(records.epochs().get(id(no_epoch)), None, "{no_epoch}");
    }
    assert_eq!(records.holders_of(3), holders(&[("Ana", ALL)]));
}

/// An epoch begun without Ben's record would be taken for one with his keys once it comes.
#[test]
fn nobody_writes_while_the_keys_of_somebody_confirmed_are_missing() {
    let mut records = Records::with_ben(Role::Editor);
    let ben = records.0.remove(&id(5)).unwrap();
    assert!(records.cannot_write(ANA, &[3]));
    records.0.insert(id(5), ben);
    assert_eq!(records.writing(ANA, &[3]), shares(3, &[("Ben", ALL)]));
}

/// Ben's own record never came here, and by now he is out. Whoever began epoch 7 had it, so Ben has the keys of that one, and
/// of those before.
#[test]
fn who_is_out_holds_nobody_up_though_their_record_is_missing_but_an_epoch_they_may_open_is_not_used() {
    let mut records = Records::with_bens_epoch(Role::Editor);
    records.0.remove(&id(5));
    records.add(8, "Ana", &[7], voided(&[4]));
    assert_eq!(
        records.holders_of(7),
        holders(&[("Ana", ALL)]),
        "as far as is known here"
    );
    assert_eq!(records.writing(ANA, &[3, 7]), begins(&[7]));
    records.0.remove(&id(8));
    records.add(8, "Ana", &[7], invited("Ben", Role::Editor, "code 2", &[4]));
    assert_eq!(records.writing(ANA, &[3, 7]), begins(&[7]));
    records.add(9, "Ana", &[8], begun(&[7]));
    assert_eq!(records.writing(ANA, &[3, 7, 9]), uses(9));
}

/// The same for an epoch that was there before, and was shared with Ben by a device that had his record.
#[test]
fn an_epoch_shared_with_somebody_whose_record_is_missing_is_not_used_once_they_are_out() {
    let mut records = Records::with_ben(Role::Editor);
    records.0.remove(&id(5));
    records.add(7, "Ana", &[6], shared(3));
    records.add(8, "Ana", &[7], voided(&[4]));
    assert_eq!(
        records.holders_of(3),
        holders(&[("Ana", ALL)]),
        "as far as is known here"
    );
    assert_eq!(records.writing(ANA, &[3]), begins(&[3]));
}

#[test]
fn an_epoch_may_follow_one_that_is_not_known_here() {
    let mut records = Records::with_ben(Role::Editor);
    records.add(7, "Ana", &[6], begun(&[3, 99]));
    assert_eq!(records.epochs().get(id(7)).unwrap().follows, ids(&[3, 99]));
    assert_eq!(records.writing(BEN, &[7]), uses(7));
}

#[test]
fn records_about_epochs_read_back_as_they_were_written() {
    let mut records = Records::with_an_epoch();
    records.add(4, "Ana", &[3], shared(3));
    for number in [3, 4] {
        let record = &records.0[&id(number)];
        assert_eq!(PeopleRecord::of_bytes(&record.to_bytes()).as_ref(), Some(record));
    }
    let printed = format!("{:?}", records.0.values().collect::<Vec<_>>());
    assert!(
        printed.contains("EpochBegun") && printed.contains("EpochShared"),
        "{printed}"
    );
}

/// Ben's changed claudia begins an epoch, says that it follows the first, and doesn't give its keys. Dave, who came in after, would by the
/// records be able to read what was written before, and nobody would see that he can't (D3276).
#[test]
fn an_epoch_whose_keys_do_not_open_the_one_it_says_to_follow_follows_it_no_more() {
    let mut records = Records::of_anas_document();
    records.add(3, "Ana", &[2], begun(&[]));
    records.add(4, "Ana", &[2], invited("Dave", Role::Editor, "code 1", &[]));
    records.add(5, "Ana", &[4], begun(&[3]));
    let held = ids(&[3, 5]);
    let does = |epochs: &Epochs| (epochs.for_writing(ANA, &held), epochs.to_give(ANA, &held));
    assert_eq!(does(&records.epochs()), (Some(uses(5)), None));
    let unopened = [(id(5), ids(&[3]))].into();
    let epochs = Epochs::without_links(&records.people(), &records.0, &unopened).unwrap();
    assert_eq!(does(&epochs), (Some(uses(5)), Some(shares(3, &[("code 1", ALL)]))));
    assert_eq!(epochs.to_follow(&held), held, "one begun now follows both");
}

#[test]
fn who_has_no_keys_of_a_document_that_has_epochs_begins_none() {
    let mut records = Records::of_anas_document();
    assert_eq!(records.epochs().for_writing(ANA, &ids(&[])), Some(begins(&[])));
    records.add(3, "Ana", &[2], begun(&[]));
    assert_eq!(records.epochs().for_writing(ANA, &ids(&[])), None);
}

/// As [`invited`], where the code opens the keys of the epochs `opens`.
fn invited_to(name: &str, code: &str, opens: &[u8]) -> PeopleChange {
    let mut change = invited(name, Role::Editor, code, &[]);
    if let PeopleChange::Invited { opens: opened, .. } = &mut change {
        opened.extend(opens.iter().map(|&epoch| (id(epoch), EpochKeysHash([9; 32]))));
    }
    change
}

#[test]
fn a_code_has_the_keys_its_invitation_says_and_no_record_more_is_needed() {
    let mut records = Records::with_an_epoch();
    records.add(4, "Ana", &[3], invited_to("Ben", "code 1", &[3]));
    assert_eq!(records.holders_of(3), holders(&[("Ana", ALL), ("code 1", ALL)]));
    assert_eq!(records.writing(ANA, &[3]), uses(3));
    // Somebody who is no owner can say so of nobody.
    records.add(5, "Stranger", &[3], invited_to("Eve", "code 2", &[3]));
    assert_eq!(records.holders_of(3), holders(&[("Ana", ALL), ("code 1", ALL)]));
    // Nor is a code said to open an epoch begun by what whoever made it did not know.
    records.add(6, "Ana", &[4], invited("Dave", Role::Editor, "code 3", &[]));
    records.add(8, "Ana", &[6], begun(&[3]));
    records.add(7, "Ana", &[4], invited_to("Frida", "code 4", &[8]));
    assert!(records.holders_of(8).contains_key(&keys("code 3")));
    assert!(!records.holders_of(8).contains_key(&keys("code 4")));
}

/// Must not break: E18.9. The key risk of giving keys afterwards: who gets them can't read the record that says so.
#[test]
fn must_not_break_who_is_given_keys_can_read_the_record_that_gives_them() {
    // Apart: a code for Ben that opens epoch 3, and Dave, for whom Ana's other device begins 7.
    let mut records = Records::with_an_epoch();
    records.add(4, "Ana", &[3], invited("Dave", Role::Editor, "code 1", &[]));
    records.add(5, "code 1", &[4], accepted(4, BEN, "Dave"));
    records.add(6, "Ana", &[4], confirmed(4, 5));
    records.add(7, "Ana", &[6], begun(&[3]));
    records.add(8, "Ana", &[4], invited_to("Carol", "code 2", &[3]));
    let sealed_for =
        |records: &Records, does: &EpochForWriting, held: &[u8]| records.epochs().sealed_for(does, &ids(held));

    let gives = records.giving(ANA, &[3, 7]).unwrap();
    assert_eq!(gives, shares(7, &[("code 2", ALL)]));
    assert_eq!(
        sealed_for(&records, &gives, &[3, 7]),
        ids(&[3, 7]),
        "the code opens 3 only"
    );
    assert_eq!(
        sealed_for(&records, &uses(7), &[3, 7]),
        ids(&[7]),
        "all others need no more"
    );

    // She came in by the code before she had the keys of 7: her own slot has the invitation's pair, so she reads what the code reads.
    records.add(9, "code 2", &[8], accepted(8, CAROL, "Carol"));
    records.add(10, "Ana", &[6, 8], confirmed(8, 9));
    let gives = records.writing(ANA, &[3, 7]);
    assert_eq!(gives, shares(7, &[("Carol", ALL)]));
    assert_eq!(sealed_for(&records, &gives, &[3, 7]), ids(&[3, 7]));
    assert_eq!(sealed_for(&records, &begins(&[7]), &[3, 7]), ids(&[3, 7]));
    // Once she has the keys of 7, the epoch it follows is enough for a new one.
    records.add(11, "Ana", &[6, 8], shared(7));
    assert_eq!(sealed_for(&records, &begins(&[7]), &[3, 7]), ids(&[7]));
}

#[test]
fn what_nobody_is_known_to_read_is_sealed_as_every_record() {
    let mut records = Records::with_an_epoch();
    assert_eq!(records.epochs().sealed_for(&uses(3), &ids(&[3])), ids(&[3]));
    records.add(4, "Ana", &[3], invited("Ben", Role::Editor, "code 1", &[]));
    let gives = records.giving(ANA, &[3]).unwrap();
    assert_eq!(records.epochs().sealed_for(&gives, &ids(&[3])), ids(&[3]));
    let first = Records::of_anas_document().epochs();
    assert_eq!(
        first.sealed_for(&begins(&[]), &ids(&[])),
        ids(&[]),
        "the first has none before it"
    );
}
