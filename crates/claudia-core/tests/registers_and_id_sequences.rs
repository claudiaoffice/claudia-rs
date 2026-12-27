//! A replica's registers and id sequences, case by case: registers set where made and where received, the losers
//! of sets made at once, lists, parents, and id lists for rows and columns.

mod document;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, DotRange, Key, OpeningId, PositionKey, Primitive, Primitives, Replica, Rights, Step, Value,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const AUTHOR: AuthorId = AuthorId(7);
const THING: Dot = Dot {
    opening: ANA,
    counter: 1,
};

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn make(replica: &mut Replica, primitives: Vec<Primitive>) -> Step<Primitives> {
    let step = replica
        .make(AUTHOR, 0, Primitives(primitives), &AllowAll)
        .expect("nothing holds what it touches");
    step.clone()
}

fn set(replica: &mut Replica, key: &Key, value: Value) -> Step<Primitives> {
    let primitive = replica.content().registers().setting(key.clone(), Some(value));
    make(replica, vec![primitive])
}

fn colour() -> Key {
    Key::of(THING, "colour")
}

fn rows() -> Key {
    Key::of(THING, "rows")
}

/// Two replicas that have each other's steps.
fn meet(one: &mut Replica, other: &mut Replica) {
    for step in other.history().steps().to_vec() {
        one.receive(step, &AllowAll);
    }
    for step in one.history().steps().to_vec() {
        other.receive(step, &AllowAll);
    }
}

#[test]
fn a_set_register_holds_its_value_where_made_and_where_received() {
    let mut ana = document::replica(ANA);
    let step = set(&mut ana, &colour(), Value::Text("red".to_owned()));
    let mut ben = document::replica(BEN);
    ben.receive(step, &AllowAll);
    for replica in [&ana, &ben] {
        assert_eq!(
            replica.content().registers().value(&colour()),
            Some(&Value::Text("red".to_owned()))
        );
    }
}

/// D3037: the later Lamport timestamp wins on every replica, and the set that lost is known everywhere.
#[test]
fn of_two_sets_made_at_once_the_later_wins_and_the_other_is_told() {
    let mut ana = document::replica(ANA);
    let mut ben = document::replica(BEN);
    set(&mut ben, &Key::of_document("unrelated"), Value::Integer(0));
    let lost = set(&mut ana, &colour(), Value::Text("red".to_owned()));
    let won = set(&mut ben, &colour(), Value::Text("blue".to_owned()));
    meet(&mut ana, &mut ben);
    assert_eq!(ana.content(), ben.content());
    let register = ana.content().registers().get(&colour()).expect("set");
    assert_eq!(register.value(), Some(&Value::Text("blue".to_owned())));
    assert_eq!(register.winning(), Some((won.id, won.stamp())));
    let losers: Vec<_> = register.losers().collect();
    assert_eq!(losers, [(lost.id, Some(&Value::Text("red".to_owned())))]);
}

/// P2P design, decision 11: two people who set different properties of one thing at once never clash; both values
/// stand and nobody lost.
#[test]
fn different_properties_of_one_thing_set_at_once_both_stand() {
    let mut ana = document::replica(ANA);
    let mut ben = document::replica(BEN);
    let size = Key::of(THING, "size");
    set(&mut ana, &colour(), Value::Text("red".to_owned()));
    set(&mut ben, &size, Value::Integer(12));
    meet(&mut ana, &mut ben);
    assert_eq!(ana.content(), ben.content());
    let registers = ana.content().registers();
    assert_eq!(registers.value(&colour()), Some(&Value::Text("red".to_owned())));
    assert_eq!(registers.value(&size), Some(&Value::Integer(12)));
    for key in [colour(), size] {
        assert_eq!(registers.get(&key).expect("set").losers().count(), 0);
    }
}

/// P2P design, decision 6: the time on a step is for people only. Ana and Ben set one colour at once; Ana's clock is
/// far ahead of Ben's, yet Ben's set, the later by Lamport timestamp, wins on every replica.
#[test]
fn the_time_for_people_decides_no_set() {
    let mut ana = document::replica(ANA);
    let mut ben = document::replica(BEN);
    let earlier = ben
        .content()
        .registers()
        .setting(Key::of_document("unrelated"), Some(Value::Integer(0)));
    ben.make(AUTHOR, 1, Primitives(vec![earlier]), &AllowAll)
        .expect("nothing holds what it touches");
    let primitive = ana.content().registers().setting(colour(), Some(Value::Integer(1)));
    let lost = ana
        .make(AUTHOR, 2_000_000_000, Primitives(vec![primitive]), &AllowAll)
        .expect("nothing holds what it touches");
    let lost = lost.id;
    let primitive = ben.content().registers().setting(colour(), Some(Value::Integer(2)));
    ben.make(AUTHOR, 2, Primitives(vec![primitive]), &AllowAll)
        .expect("nothing holds what it touches");
    meet(&mut ana, &mut ben);
    for replica in [&ana, &ben] {
        let register = replica.content().registers().get(&colour()).expect("set");
        assert_eq!(register.value(), Some(&Value::Integer(2)));
        assert_eq!(register.losers().map(|(id, _)| id).collect::<Vec<_>>(), [lost]);
    }
}

#[test]
fn a_set_made_after_seeing_both_leaves_nobody_lost() {
    let mut ana = document::replica(ANA);
    let mut ben = document::replica(BEN);
    set(&mut ana, &colour(), Value::Integer(1));
    set(&mut ben, &colour(), Value::Integer(2));
    meet(&mut ana, &mut ben);
    set(&mut ana, &colour(), Value::Integer(3));
    meet(&mut ana, &mut ben);
    let register = ben.content().registers().get(&colour()).expect("set");
    assert_eq!(register.value(), Some(&Value::Integer(3)));
    assert_eq!(register.losers().count(), 0);
}

/// Refuses every step that sets a register.
struct RefuseSets;

impl Rights<Primitives> for RefuseSets {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        !step
            .payload
            .0
            .iter()
            .any(|primitive| matches!(primitive, Primitive::Set { .. }))
    }

    fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
        true
    }
}

#[test]
fn a_refused_set_changes_no_register() {
    let mut ana = document::replica(ANA);
    let primitive = ana.content().registers().setting(colour(), Some(Value::Integer(1)));
    ana.make(AUTHOR, 0, Primitives(vec![primitive]), &RefuseSets)
        .expect("nothing holds what it touches");
    assert_eq!(ana.content().registers().get(&colour()), None);
}

#[test]
fn things_moved_by_one_step_stand_together_in_their_list() {
    let mut ana = document::replica(ANA);
    let things: Vec<Dot> = (1..=3).map(|counter| Dot { opening: BEN, counter }).collect();
    let keys = PositionKey::between(None, None, ANA, 3);
    let primitives = things
        .iter()
        .zip(keys)
        .rev()
        .map(|(&thing, key)| {
            ana.content()
                .registers()
                .setting(Key::of(thing, "place"), Some(Value::Position(key)))
        })
        .collect();
    make(&mut ana, primitives);
    assert_eq!(ana.content().registers().ordered("place"), things);
}

#[test]
fn a_loop_of_parents_made_at_once_is_broken_the_same_way_everywhere() {
    let one = Dot {
        opening: ANA,
        counter: 9,
    };
    let two = Dot {
        opening: BEN,
        counter: 9,
    };
    let mut ana = document::replica(ANA);
    let mut ben = document::replica(BEN);
    set(&mut ana, &Key::of(one, "parent"), Value::Id(two));
    set(&mut ben, &Key::of(two, "parent"), Value::Id(one));
    meet(&mut ana, &mut ben);
    for replica in [&ana, &ben] {
        let registers = replica.content().registers();
        assert_eq!(registers.parent(one, "parent"), Some(two));
        assert_eq!(registers.parent(two, "parent"), None);
    }
}

#[test]
fn rows_take_the_steps_dots_and_are_deleted_like_characters() {
    let mut ana = document::replica(ANA);
    let step = make(
        &mut ana,
        vec![Primitive::InsertIds {
            sequence: rows(),
            after: None,
            count: 3,
        }],
    );
    assert_eq!(
        step.last(),
        Dot {
            opening: ANA,
            counter: 3
        }
    );
    let second = Dot {
        opening: ANA,
        counter: 2,
    };
    make(
        &mut ana,
        vec![Primitive::DeleteIds {
            sequence: rows(),
            ranges: vec![DotRange {
                opening: ANA,
                first: 2,
                last: 2,
            }],
        }],
    );
    let rows = ana.content().id_list(&rows()).expect("inserted");
    assert_eq!(rows.len(), 2);
    assert!(rows.contains(second));
    assert_eq!(
        rows.id_at(1),
        Some(Dot {
            opening: ANA,
            counter: 3
        })
    );
    assert_eq!(ana.content().text(&self::rows()), None);
}

#[test]
fn the_inserts_of_a_step_take_its_dots_across_texts_and_id_lists() {
    let mut ana = document::replica(ANA);
    let body = Key::of_document("body");
    let step = make(
        &mut ana,
        vec![
            Primitive::InsertIds {
                sequence: rows(),
                after: None,
                count: 2,
            },
            Primitive::Insert {
                sequence: body.clone(),
                after: None,
                text: "ab".to_owned(),
            },
        ],
    );
    assert_eq!(
        step.last(),
        Dot {
            opening: ANA,
            counter: 4
        }
    );
    let text = ana.content().text(&body).expect("inserted");
    assert_eq!(
        text.id_at(0),
        Some(Dot {
            opening: ANA,
            counter: 3
        })
    );
}

/// A step's span counts at most `u32::MAX` dots; inserts past them are passed over, so that the opening's next step
/// never names a character or id with a dot used already.
#[test]
fn inserts_past_the_last_dot_of_a_step_are_passed_over() {
    let mut ana = document::replica(ANA);
    let body = Key::of_document("body");
    make(
        &mut ana,
        vec![
            Primitive::InsertIds {
                sequence: rows(),
                after: None,
                count: u32::MAX - 1,
            },
            Primitive::Insert {
                sequence: body.clone(),
                after: None,
                text: "abc".to_owned(),
            },
        ],
    );
    make(
        &mut ana,
        vec![Primitive::Insert {
            sequence: body.clone(),
            after: None,
            text: "x".to_owned(),
        }],
    );
    assert_eq!(ana.content().text(&body).expect("inserted").text(), "xa");
}
