use super::*;

const CHEAP: PasswordCost = PasswordCost::cheap();

fn salt() -> DocumentSalt {
    DocumentSalt::of_document(b"Thesis")
}

fn content(user: u64) -> KeySlotContent {
    KeySlotContent {
        user,
        signing: SigningKeyPair::draw().unwrap(),
        receiving: ReceivingKeyPair::draw().unwrap(),
        invitation_receiving: None,
        key_records_secret: Secret::new([7; 32]),
        first_people_record: [9; 32],
    }
}

fn key(name: &str, secret: &str) -> KeySlotKey {
    KeySlotKey::derive(salt(), name, secret, CHEAP).unwrap()
}

/// The user of the slot `name` and `secret` open among `slots`, and its place.
fn opened(slots: &[Vec<u8>], name: &str, secret: &str) -> Option<(u64, usize)> {
    match open_key_slot(slots, salt(), name, secret).unwrap() {
        KeySlotTry::Opened { slots, .. } => slots.first().map(|(slot, content)| (content.user, *slot)),
        KeySlotTry::NoneOpened { .. } => None,
    }
}

/// Must not break: E18.14. The key risk of a key slot: it opens for somebody who has not the right name and password.
#[test]
fn must_not_break_a_slot_opens_by_its_name_and_secret_only() {
    let slots = [
        key("Ana", "Secret123").seal(&content(1)).unwrap(),
        key("Ben", "K7M2Q9XD").seal(&content(2)).unwrap(),
    ];
    assert_eq!(opened(&slots, " ana ", "Secret123"), Some((1, 0)));
    assert_eq!(
        opened(&slots, "Ben", "K7M2Q9XD"),
        Some((2, 1)),
        "a code opens as a password does"
    );
    assert_eq!(opened(&slots, "Ana", "secret123"), None);
    assert_eq!(opened(&slots, "Ana", "K7M2Q9XD"), None);
    assert_eq!(opened(&slots, "Carla", "Secret123"), None);
    let elsewhere = open_key_slot(&slots, DocumentSalt::of_document(b"Budget"), "Ana", "Secret123").unwrap();
    assert!(
        matches!(elsewhere, KeySlotTry::NoneOpened { .. }),
        "in another document"
    );
}

#[test]
fn a_slot_gives_back_what_it_holds_and_the_key_that_seals_the_next() {
    let held = content(0x0102_0304_0506_0708);
    let slot = key("Ana", "Secret123").seal(&held).unwrap();
    let KeySlotTry::Opened { slots, key } = open_key_slot(&[&slot, &slot], salt(), "Ana", "Secret123").unwrap() else {
        panic!("the slot opens")
    };
    assert_eq!(
        slots.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
        [0, 1],
        "every one of them"
    );
    let content = &slots[0].1;
    assert_eq!(content.user, held.user);
    assert_eq!(content.signing.public(), held.signing.public());
    assert_eq!(content.receiving.public().unwrap(), held.receiving.public().unwrap());
    assert_eq!(content.key_records_secret, held.key_records_secret);
    assert_eq!(content.first_people_record, held.first_people_record);
    assert!(key.open(&key.seal(&held).unwrap()).is_some());
}

/// Whoever came in and isn't confirmed yet reads with the invitation's pair what was sealed for it, also after a restart.
#[test]
fn a_slot_also_holds_the_pair_of_an_invitation_and_looks_the_same_without_one() {
    let key = key("Ben", "Secret123");
    let pair = ReceivingKeyPair::draw().unwrap();
    let with = KeySlotContent {
        invitation_receiving: Some(ReceivingKeyPair::of_private(&pair.private()).unwrap()),
        ..content(2)
    };
    let slots = [&with, &content(2)].map(|content| key.seal(content).unwrap());
    assert_eq!(slots[0].len(), slots[1].len());
    let [held, none] = slots.map(|slot| key.open(&slot).unwrap());
    let held_pair = held.invitation_receiving.unwrap();
    assert_eq!(held_pair.public().unwrap(), pair.public().unwrap());
    assert_eq!(held.key_records_secret, with.key_records_secret, "what stands after it");
    assert!(none.invitation_receiving.is_none());
}

/// The numbers of D3201: a change to any is a new version.
#[test]
fn the_bytes_of_a_slot_are_as_the_decision_says() {
    let key = key("Ana", "Secret123");
    let slot = key.seal(&content(1)).unwrap();
    assert_eq!(KEY_SLOT, 289);
    assert_eq!(slot.len(), 289);
    assert_eq!(slot[..13], [1, 0, 0, 0, 32, 0, 0, 0, 1, 0, 0, 0, 4]);
    assert_eq!(slot[13..45], key.locator());
    assert_ne!(slot, key.seal(&content(1)).unwrap(), "a nonce of its own");
}

/// Worked out once apart from this code, in Python: a change would lock everybody out of their documents.
#[test]
fn a_name_and_a_password_always_find_the_same_slot() {
    let locator = key("Ana", "Secret123").locator();
    assert_eq!(locator.to_vec(), crate::hex::unhex(LOCATOR));
}

const LOCATOR: &str = "2c37bb6c50b7674e96fd2ef73f55157de0a793bdf1b645a822d7eaae19b4da27";

#[test]
fn a_slot_changed_anywhere_or_cut_short_does_not_open() {
    let key = key("Ana", "Secret123");
    let slot = key.seal(&content(1)).unwrap();
    for at in 0..slot.len() {
        let mut changed = slot.clone();
        changed[at] ^= 1;
        assert!(key.open(&changed).is_none(), "changed at {at}");
        assert!(key.open(&slot[..at]).is_none(), "cut at {at}");
    }
}

#[test]
fn junk_under_a_users_own_locator_does_not_hide_their_slot() {
    let slot = key("Ana", "Secret123").seal(&content(1)).unwrap();
    let mut junk = slot.clone();
    junk[CLEAR + 20] ^= 1;
    assert_eq!(opened(&[junk, slot], "Ana", "Secret123"), Some((1, 1)));
}

/// So that a code used already is told from one mistyped, once its slot is gone.
#[test]
fn a_secret_that_opens_nothing_says_where_its_slot_would_be() {
    let others = unused_key_slots(&Secret::new([9; 32]), CHEAP, 1);
    let KeySlotTry::NoneOpened { locators } = open_key_slot(&others, salt(), "Ben", "K7M2Q9XD").unwrap() else {
        panic!("nothing opens")
    };
    assert_eq!(locators, [key("Ben", "K7M2Q9XD").locator()]);
}

/// A slot of `cost`, which opens by nothing.
fn slot_of(memory: u32, passes: u32) -> Vec<u8> {
    let mut slot = vec![0; KEY_SLOT];
    slot[0] = VERSION;
    slot[1..5].copy_from_slice(&memory.to_be_bytes());
    slot[5..9].copy_from_slice(&passes.to_be_bytes());
    slot[9..13].copy_from_slice(&4_u32.to_be_bytes());
    slot
}

#[test]
fn a_secret_is_tried_at_version_1s_cost_first_and_at_three_others_at_most() {
    let slots: Vec<Vec<u8>> = [10, 9, 3, 8, 7, 11, 3].map(|passes| slot_of(262_144, passes)).into();
    let passes: Vec<u8> = costs_to_try(&slots).iter().map(|cost| cost.to_bytes()[7]).collect();
    assert_eq!(passes, [3, 7, 8, 9]);
}

#[test]
fn what_is_no_slot_of_this_version_names_no_cost() {
    let slot = slot_of(262_144, 3);
    assert_eq!(cost_of(&slot), Some(PasswordCost::VERSION_1));
    assert_eq!(cost_of(&slot[1..]), None);
    assert_eq!(cost_of(&[]), None);
    let mut later = slot;
    later[0] = 2;
    assert_eq!(cost_of(&later), None);
}

#[test]
fn unused_slots_bring_the_number_up_to_a_multiple_of_eight_and_are_the_same_everywhere() {
    let number = |used| unused_key_slots(&Secret::new([9; 32]), CHEAP, used).len();
    assert_eq!([0, 1, 7, 8, 9].map(number), [0, 7, 1, 0, 7]);
    let unused = unused_key_slots(&Secret::new([9; 32]), CHEAP, 1);
    assert_eq!(unused, unused_key_slots(&Secret::new([9; 32]), CHEAP, 1));
    assert_eq!(
        unused[..2],
        unused_key_slots(&Secret::new([9; 32]), CHEAP, 6),
        "a slot more takes one away"
    );
    assert_ne!(
        unused,
        unused_key_slots(&Secret::new([8; 32]), CHEAP, 1),
        "of another document"
    );
    let real = key("Ana", "Secret123").seal(&content(1)).unwrap();
    for (at, slot) in unused.iter().enumerate() {
        assert_eq!(slot.len(), real.len());
        assert_eq!(slot[..COST_END], real[..COST_END]);
        assert!(!unused[..at].contains(slot));
    }
}

#[test]
fn a_secret_is_never_shown() {
    let shown = format!("{:?} {:?}", content(1), key("Ana", "Secret123").sealing);
    assert!(shown.contains("Secret { .. }"), "{shown}");
    assert!(!shown.contains("7, 7"), "{shown}");
}
