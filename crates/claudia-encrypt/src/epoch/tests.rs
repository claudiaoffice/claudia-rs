use super::*;
use crate::hex::unhex;

const EPOCH: EpochId = [7; 32];

/// Of the keys of 32 ones, twos, threes and fours: people, view, steps and chat.
const HASHES: [&str; 4] = [
    "7f98d87963e8c24028c0537d95f13ffc05733bb35fd47c8410cf53b81d899498",
    "1b670a71dd7d6b94cd93740dcf1a017fd9ab34bafaf67045ef74b20e666b1ffc",
    "29522a52787d3b84509173921c47db5cc5bc6a807c84a46fe970dedf8c3eed7c",
    "fc706ae74562b842dfff98ddde16b96cfcd25fbddbceba56bf019aeee5907bc4",
];
const STEP_COMMAND_KEY: &str = "1294fa13f6ddaa6603fe111701c297dbdda319f4362ed7711ff7858a8240100d";

struct Holder {
    receiving: ReceivingKeyPair,
    own: Secret,
}

fn holder() -> Holder {
    Holder {
        receiving: ReceivingKeyPair::draw().unwrap(),
        own: Secret::new(crate::random::bytes().unwrap()),
    }
}

fn opened(entries: &[Vec<u8>], epoch: &EpochId, hashes: &EpochKeyHashes, holder: &Holder) -> Option<EpochKeys> {
    open_epoch_entry(entries, epoch, hashes, &holder.receiving, &holder.own)
}

/// Must not break: E18.9. The key risk of an epoch's entries: somebody gets keys who is no holder, or a viewer those of the
/// steps.
#[test]
fn must_not_break_each_holder_gets_the_keys_of_their_role_and_nobody_else_any() {
    let keys = EpochKeys::draw().unwrap();
    let hashes = keys.hashes().unwrap();
    let (ana, ben, carla, dave) = (holder(), holder(), holder(), holder());
    let entries = epoch_entries(
        &EPOCH,
        &[
            (KeyHolder::Own(&ana.own), &keys),
            (KeyHolder::Receiving(&ben.receiving.public().unwrap()), &keys),
            (
                KeyHolder::Receiving(&carla.receiving.public().unwrap()),
                &keys.for_viewer(),
            ),
        ],
    )
    .unwrap();
    assert_eq!(opened(&entries, &EPOCH, &hashes, &ana), Some(keys.clone()));
    assert_eq!(opened(&entries, &EPOCH, &hashes, &ben), Some(keys.clone()));
    let carlas = opened(&entries, &EPOCH, &hashes, &carla).unwrap();
    assert_eq!(carlas, keys.for_viewer());
    assert!(carlas.object_key(SealedKind::View, b"1").is_some());
    assert!(carlas.object_key(SealedKind::StepCommand, b"1").is_none());
    assert_eq!(opened(&entries, &EPOCH, &hashes, &dave), None);
    assert_eq!(opened(&entries, &[8; 32], &hashes, &ben), None, "of another epoch");
}

/// An entry is added when somebody who may only look becomes an editor; theirs from before is still there.
#[test]
fn of_two_entries_the_one_with_more_keys_counts_in_any_order() {
    let keys = EpochKeys::draw().unwrap();
    let hashes = keys.hashes().unwrap();
    let carla = holder();
    let public = carla.receiving.public().unwrap();
    for holder in [KeyHolder::Own(&carla.own), KeyHolder::Receiving(&public)] {
        let viewers = epoch_entries(&EPOCH, &[(KeyHolder::Own(&carla.own), &keys.for_viewer())]).unwrap();
        let editors = epoch_entries(&EPOCH, &[(holder, &keys)]).unwrap();
        for entries in [[viewers.clone(), editors.clone()].concat(), [editors, viewers].concat()] {
            assert_eq!(opened(&entries, &EPOCH, &hashes, &carla), Some(keys.clone()));
        }
    }
}

#[test]
fn entries_look_alike_and_come_in_eights() {
    let keys = EpochKeys::draw().unwrap();
    let people: Vec<_> = (0..9).map(|_| holder()).collect();
    let of = |count: usize| {
        let holders: Vec<_> = people[..count]
            .iter()
            .map(|one| (KeyHolder::Own(&one.own), &keys))
            .collect();
        epoch_entries(&EPOCH, &holders).unwrap()
    };
    for (count, expected) in [(0, 0), (1, 8), (8, 8), (9, 16)] {
        let entries = of(count);
        assert_eq!(entries.len(), expected);
        assert!(entries.is_sorted(), "the order says nothing of who is who");
        for entry in &entries {
            assert_eq!(entry.len(), EPOCH_ENTRY);
            assert!(
                is_key(&ReceivingPublicKey(*entry.first_chunk().unwrap())),
                "each begins with a point"
            );
        }
    }
    let public = people[0].receiving.public().unwrap();
    let received = epoch_entries(&EPOCH, &[(KeyHolder::Receiving(&public), &keys.for_viewer())]).unwrap();
    assert!(received.iter().all(|entry| entry.len() == EPOCH_ENTRY));
}

/// Anybody chooses their own public key: a bad one must not keep the others from getting theirs.
#[test]
fn a_holder_whose_key_is_none_gets_nothing_and_holds_up_nobody() {
    let keys = EpochKeys::draw().unwrap();
    let ana = holder();
    let holders = [
        (KeyHolder::Receiving(&ReceivingPublicKey([9; PUBLIC_KEY])), &keys),
        (KeyHolder::Own(&ana.own), &keys),
    ];
    let entries = epoch_entries(&EPOCH, &holders).unwrap();
    assert_eq!(entries.len(), 8);
    assert_eq!(opened(&entries, &EPOCH, &keys.hashes().unwrap(), &ana), Some(keys));
}

/// HPKE does not say who sealed: a removed user could send keys of their own (D3193).
#[test]
fn keys_that_do_not_fit_the_epochs_hashes_are_passed_over() {
    let (keys, junk) = (EpochKeys::draw().unwrap(), EpochKeys::draw().unwrap());
    let ben = holder();
    let public = ben.receiving.public().unwrap();
    let sealed = |keys: &EpochKeys| epoch_entries(&EPOCH, &[(KeyHolder::Receiving(&public), keys)]).unwrap();
    let hashes = keys.hashes().unwrap();
    assert_eq!(opened(&sealed(&junk), &EPOCH, &hashes, &ben), None);
    let both = [sealed(&junk), sealed(&keys)].concat();
    assert_eq!(
        opened(&both, &EPOCH, &hashes, &ben),
        Some(keys.clone()),
        "the right one is found beside it"
    );
    for part in 0..4 {
        let mut other = hashes.clone();
        other.0[part][0] ^= 1;
        assert!(!keys.fit(&other), "part {part}");
    }
    assert!(keys.for_viewer().fit(&hashes));
}

#[test]
fn an_epoch_opens_the_one_before_each_part_by_its_own() {
    let (older, newer) = (EpochKeys::draw().unwrap(), EpochKeys::draw().unwrap());
    let hashes = older.hashes().unwrap();
    let sealed = newer.seal_older(&EPOCH, &older).unwrap().unwrap();
    assert_eq!(newer.open_older(&EPOCH, &hashes, &sealed), Some(older.clone()));
    assert_eq!(
        newer.for_viewer().open_older(&EPOCH, &hashes, &sealed),
        Some(older.for_viewer())
    );
    assert_eq!(older.open_older(&EPOCH, &hashes, &sealed), None);
    assert_eq!(
        newer.open_older(&[8; 32], &hashes, &sealed),
        None,
        "said to be another epoch's"
    );
    assert_eq!(newer.open_older(&EPOCH, &newer.hashes().unwrap(), &sealed), None);
    assert_eq!(newer.open_older(&EPOCH, &hashes, &sealed[1..]), None);
    assert_eq!(newer.open_older(&EPOCH, &hashes, &[&sealed[..], &[0]].concat()), None);
    assert_eq!(newer.for_viewer().seal_older(&EPOCH, &older).unwrap(), None);
    assert_eq!(newer.seal_older(&EPOCH, &older.for_viewer()).unwrap(), None);
}

#[test]
fn an_object_opens_only_as_its_kind_and_of_its_opening() {
    let keys = EpochKeys::draw().unwrap();
    let key = |kind, of: &[u8]| keys.object_key(kind, of).unwrap();
    let sealed = key(SealedKind::StepCommand, b"1").seal(b"clear", b"content").unwrap();
    assert_eq!(
        *key(SealedKind::StepCommand, b"1").open(b"clear", &sealed).unwrap(),
        b"content"
    );
    assert_eq!(key(SealedKind::StepCommand, b"1").open(b"other", &sealed), None);
    assert_eq!(key(SealedKind::StepCommand, b"2").open(b"clear", &sealed), None);
    for kind in ALL_KINDS.into_iter().filter(|&kind| kind != SealedKind::StepCommand) {
        assert_eq!(key(kind, b"1").open(b"clear", &sealed), None, "{kind:?}");
    }
    let other = EpochKeys::draw().unwrap();
    let other = other.object_key(SealedKind::StepCommand, b"1").unwrap();
    assert_eq!(other.open(b"clear", &sealed), None);
}

const ALL_KINDS: [SealedKind; 9] = [
    SealedKind::PeopleRecord,
    SealedKind::OpeningRecord,
    SealedKind::StepPast,
    SealedKind::StepCommand,
    SealedKind::LockEntry,
    SealedKind::Acknowledgement,
    SealedKind::Presence,
    SealedKind::Preview,
    SealedKind::View,
];

/// The part each kind belongs to (D3193). None of them is the chat's.
#[test]
fn each_kind_is_sealed_with_the_key_of_its_part() {
    let keys = EpochKeys::draw().unwrap();
    let (steps, _) = keys.steps_and_chat.as_ref().unwrap();
    for kind in ALL_KINDS {
        let part = match kind {
            SealedKind::PeopleRecord => &keys.people,
            SealedKind::View => &keys.view,
            _ => steps,
        };
        let sealed = keys.object_key(kind, b"1").unwrap().seal(b"", b"content").unwrap();
        let opened = ObjectKey::derive(part, kind.label(), b"1").open(b"", &sealed);
        assert_eq!(
            opened.as_deref().map(Vec::as_slice),
            Some(b"content".as_slice()),
            "{kind:?}"
        );
    }
}

/// Someone who may only look has the keys of the people and the view (D3193), and of nothing else.
#[test]
fn a_viewers_keys_seal_only_people_and_view() {
    let viewer = EpochKeys::draw().unwrap().for_viewer();
    for kind in ALL_KINDS {
        let may = matches!(kind, SealedKind::PeopleRecord | SealedKind::View);
        assert_eq!(viewer.object_key(kind, b"1").is_some(), may, "{kind:?}");
    }
    assert!(viewer.hashes().is_none());
    assert_eq!(viewer.for_viewer(), viewer);
}

/// Worked out apart from this code, in Python: a change to either is a new version.
#[test]
fn hashes_and_object_keys_are_as_written_down() {
    let keys = EpochKeys::of_bytes(&[[1; 32], [2; 32], [3; 32], [4; 32]]);
    let hashes = keys.hashes().unwrap();
    assert_eq!(hashes.0.map(|hash| hash.to_vec()), HASHES.map(unhex));
    let key = keys.object_key(SealedKind::StepCommand, b"opening").unwrap();
    assert_eq!(key.0.bytes().to_vec(), unhex(STEP_COMMAND_KEY));
}

#[test]
fn keys_are_never_shown() {
    let keys = EpochKeys::of_bytes(&[[0xab; 32]; 4]);
    let key = keys.object_key(SealedKind::View, b"").unwrap();
    let said = format!("{keys:?} {key:?}");
    assert!(!said.contains("171") && !said.contains("ab, ab"), "{said}");
}
