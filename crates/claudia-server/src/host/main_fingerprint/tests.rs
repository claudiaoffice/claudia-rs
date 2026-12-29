use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, OpeningId, Primitive, Primitives, Replica, Step, Value,
};
use claudia_core::storage::MemoryStore;

use super::*;

fn insert(sequence: &str, after: Option<Dot>, text: &str) -> Primitive {
    Primitive::Insert {
        sequence: Key::of_document(sequence),
        after,
        text: text.to_owned(),
    }
}

fn replica(opening: u64) -> Replica<MemoryStore> {
    Replica::new(OpeningId::from_random(opening.into()))
}

/// A document typed by Ana: "hello" in `text`, its "h" deleted, a row in `rows`, its title set.
fn anas_document() -> (Replica<MemoryStore>, Vec<Step<Primitives>>) {
    let mut ana = replica(1);
    let author = AuthorId(1);
    let mut steps = Vec::new();
    let created = ana
        .create(author, 0, Primitives(vec![insert("body", None, "hello")]), &AllowAll)
        .unwrap()
        .clone();
    let h = created.id;
    steps.push(created);
    let edits = Primitives(vec![
        Primitive::Delete {
            sequence: Key::of_document("body"),
            ranges: vec![DotRange::of(h)],
        },
        Primitive::InsertIds {
            sequence: Key::of_document("rows"),
            after: None,
            count: 1,
        },
        Primitive::Set {
            register: Key::of_document("title"),
            value: Some(Value::Text("Greeting".into())),
            replaces: Vec::new(),
        },
    ]);
    steps.push(ana.make(author, 1, edits, &AllowAll).unwrap().clone());
    (ana, steps)
}

#[test]
fn main_shows_the_visible_text_ids_and_registers_and_its_heads() {
    let (ana, steps) = anas_document();
    let fingerprint = MainFingerprint::of(&ana);
    assert_eq!(fingerprint.version, MAIN_FINGERPRINT_VERSION);
    assert_eq!(
        fingerprint.heads,
        ana.main().heads().iter().copied().collect::<Vec<_>>()
    );
    assert_eq!(
        fingerprint.texts,
        [KeyedText {
            key: Key::of_document("body"),
            text: "ello".into()
        }]
    );
    let row = Dot {
        opening: steps[1].id.opening,
        counter: steps[1].id.counter,
    };
    assert_eq!(
        fingerprint.id_lists,
        [KeyedIds {
            key: Key::of_document("rows"),
            ids: vec![row]
        }]
    );
    assert_eq!(
        fingerprint.registers,
        [KeyedValue {
            key: Key::of_document("title"),
            value: Value::Text("Greeting".into())
        }]
    );
    assert_eq!(fingerprint.pending, []);
    assert_eq!(fingerprint.crossings, []);
}

#[test]
fn an_empty_document_shows_nothing() {
    let fingerprint = MainFingerprint::of(&replica(1));
    assert_eq!(fingerprint.heads, []);
    assert!(fingerprint.texts.is_empty() && fingerprint.id_lists.is_empty() && fingerprint.registers.is_empty());
}

/// Must not break: E18.2. The key risk of the fingerprint: two replicas that hold the same steps, taken in in another
/// order, would be told apart, and every end-to-end test of convergence would fail for nothing (D3100).
#[test]
fn must_not_break_two_replicas_with_the_same_steps_in_another_order_have_one_fingerprint() {
    let (ana, mut steps) = anas_document();
    let mut ben = replica(2);
    // Ben's own step, after Ana's first, which Ana takes in after her second: concurrent with it.
    ben.receive(steps[0].clone(), &AllowAll).unwrap();
    let after = Some(Dot {
        opening: steps[0].id.opening,
        counter: steps[0].id.counter + 4,
    });
    let own = ben
        .make(AuthorId(2), 2, Primitives(vec![insert("body", after, "!")]), &AllowAll)
        .unwrap()
        .clone();
    ben.receive(steps[1].clone(), &AllowAll).unwrap();
    let mut ana = ana;
    ana.receive(own.clone(), &AllowAll).unwrap();
    steps.push(own);
    let (anas, bens) = (MainFingerprint::of(&ana), MainFingerprint::of(&ben));
    assert_eq!(anas, bens);
    assert_eq!(anas.texts[0].text, "ello!");
    assert_eq!(anas.heads.len(), 2);
}

#[test]
fn a_text_emptied_and_a_register_cleared_show_nothing() {
    let mut ana = replica(1);
    let author = AuthorId(1);
    let created = ana
        .create(author, 0, Primitives(vec![insert("body", None, "x")]), &AllowAll)
        .unwrap()
        .id;
    let set = ana
        .make(
            author,
            1,
            Primitives(vec![Primitive::Set {
                register: Key::of_document("title"),
                value: Some(Value::Integer(1)),
                replaces: Vec::new(),
            }]),
            &AllowAll,
        )
        .unwrap()
        .id;
    let emptied = Primitives(vec![
        Primitive::Delete {
            sequence: Key::of_document("body"),
            ranges: vec![DotRange::of(created)],
        },
        Primitive::Set {
            register: Key::of_document("title"),
            value: None,
            replaces: vec![set],
        },
    ]);
    ana.make(author, 2, emptied, &AllowAll).unwrap();
    let fingerprint = MainFingerprint::of(&ana);
    assert!(fingerprint.texts.is_empty() && fingerprint.registers.is_empty());
}

#[test]
fn a_fingerprint_is_json_with_its_version_first() {
    let (ana, _) = anas_document();
    let json = serde_json::to_string(&MainFingerprint::of(&ana)).unwrap();
    assert!(
        json.starts_with(r#"{"version":2,"heads":[{"opening":"00000000000000000000000000000001","#),
        "{json}"
    );
    assert!(
        json.contains(r#"{"key":{"property":"body","thing":null},"text":"ello"}"#),
        "{json}"
    );
    assert!(json.contains(r#""value":{"Text":"Greeting"}"#), "{json}");
}

#[test]
fn a_step_held_back_by_a_claim_shows_as_pending_and_not_in_the_text() {
    let mut ana = replica(1);
    let created = ana
        .create(
            AuthorId(1),
            0,
            Primitives(vec![insert("body", None, "hello")]),
            &AllowAll,
        )
        .unwrap()
        .clone();
    let mut ben = replica(2);
    ben.receive(created.clone(), &AllowAll).unwrap();
    ana.claim(AuthorId(1), 1, &Branch::Main, vec![DotRange::of(created.id)])
        .unwrap();
    let deleting = Primitives(vec![Primitive::Delete {
        sequence: Key::of_document("body"),
        ranges: vec![DotRange::of(created.id)],
    }]);
    let bens = ben.make(AuthorId(2), 1, deleting, &AllowAll).unwrap().clone();
    ana.receive(bens.clone(), &AllowAll).unwrap();
    let fingerprint = MainFingerprint::of(&ana);
    assert_eq!(fingerprint.pending, [bens.id]);
    assert_eq!(fingerprint.texts[0].text, "hello");
}

#[test]
fn a_removal_that_crossed_work_shows_with_the_work_it_crossed() {
    let mut ana = replica(1);
    let rows = Primitives(vec![Primitive::InsertIds {
        sequence: Key::of_document("rows"),
        after: None,
        count: 1,
    }]);
    let created = ana.create(AuthorId(1), 0, rows, &AllowAll).unwrap().clone();
    let mut ben = replica(2);
    ben.receive(created.clone(), &AllowAll).unwrap();
    let height = Primitives(vec![Primitive::Set {
        register: Key::of(created.id, "height"),
        value: Some(Value::Integer(2)),
        replaces: Vec::new(),
    }]);
    let bens = ben.make(AuthorId(2), 1, height, &AllowAll).unwrap().clone();
    let removing = Primitives(vec![Primitive::DeleteIds {
        sequence: Key::of_document("rows"),
        ranges: vec![DotRange::of(created.id)],
    }]);
    let removal = ana.make(AuthorId(1), 1, removing, &AllowAll).unwrap().id;
    ana.receive(bens.clone(), &AllowAll).unwrap();
    let fingerprint = MainFingerprint::of(&ana);
    assert_eq!(
        fingerprint.crossings,
        [RemovalCrossing {
            removal,
            crossed: vec![bens.id]
        }]
    );
    assert_eq!(fingerprint.id_lists[0].ids, [created.id]);
}

#[test]
fn a_deleted_id_is_left_out_of_its_list() {
    let mut ana = replica(1);
    let rows = Primitives(vec![Primitive::InsertIds {
        sequence: Key::of_document("rows"),
        after: None,
        count: 2,
    }]);
    let first = ana.create(AuthorId(1), 0, rows, &AllowAll).unwrap().id;
    let second = Dot {
        opening: first.opening,
        counter: first.counter + 1,
    };
    let removing = Primitives(vec![Primitive::DeleteIds {
        sequence: Key::of_document("rows"),
        ranges: vec![DotRange::of(first)],
    }]);
    ana.make(AuthorId(1), 1, removing, &AllowAll).unwrap();
    assert_eq!(MainFingerprint::of(&ana).id_lists[0].ids, [second]);
}
