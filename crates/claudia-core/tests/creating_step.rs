//! The creating step (D3055, Taiga #1021): "New document" on one device makes it, after nothing, named by its own id,
//! which names main on every replica; every other replica starts empty and receives it first, and every later step
//! comes after it.
#![expect(
    clippy::expect_used,
    reason = "the tests, where a step not made is the failure wanted"
)]

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, MakeError, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives,
    Replica, Rights, Step, UndoError,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const HER: AuthorId = AuthorId(1);
const HIM: AuthorId = AuthorId(2);

fn body() -> Key {
    Key::of_document("body")
}

/// What "New document" lowers into for a compose: the first paragraph break of its body (D3045).
fn first_break() -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: body(),
        after: None,
        text: PARAGRAPH_BREAK.to_string(),
    }])
}

/// The insert of `typed` after the character `after`.
fn typing(after: Dot, typed: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: body(),
        after: Some(after),
        text: typed.to_owned(),
    }])
}

fn text(replica: &mut Replica, branch: &Branch) -> String {
    replica
        .branch(branch)
        .content()
        .text(&body())
        .map_or_default(claudia_core::replication::Sequence::text)
}

/// Ana's new compose, and its creating step.
fn new_compose() -> (Replica, Step<Primitives>) {
    let mut ana = Replica::new(ANA);
    let creating = ana
        .create(HER, 1_700_000_000, first_break(), &AllowAll)
        .expect("an empty replica creates a document")
        .clone();
    (ana, creating)
}

#[test]
fn a_new_document_is_its_creating_step_and_holds_one_empty_paragraph() {
    let (mut ana, creating) = new_compose();
    assert!(creating.is_creating());
    assert_eq!(creating.parents.len(), 0);
    assert_eq!(creating.branch, creating.id);
    assert_eq!(creating.author, HER);
    assert_eq!(ana.history().creating_step(), Some(creating.id));
    assert_eq!(text(&mut ana, &Branch::Main), PARAGRAPH_BREAK.to_string());
    assert_eq!(ana.main().heads(), &[creating.id].into());
}

#[test]
fn main_is_named_by_the_creating_step_on_every_replica() {
    let (mut ana, creating) = new_compose();
    let mut ben = Replica::new(BEN);
    assert_eq!(ben.history().creating_step(), None);
    let Ok(delivered) = ben.receive(creating.clone(), &AllowAll);
    assert_eq!(delivered, [creating.id]);
    assert_eq!(ben.history().creating_step(), Some(creating.id));
    let hers = ana
        .make(HER, 0, typing(creating.id, "a"), &AllowAll)
        .expect("nothing holds a new document")
        .clone();
    let his = ben
        .make(HIM, 0, typing(creating.id, "b"), &AllowAll)
        .expect("nothing holds a new document")
        .clone();
    for step in [&hers, &his] {
        assert_eq!(step.branch, creating.id, "every step names its branch, main included");
        assert_eq!(
            step.parents,
            [creating.id],
            "every later step comes after the creating step"
        );
    }
    let Ok(_) = ana.receive(his, &AllowAll);
    let Ok(_) = ben.receive(hers, &AllowAll);
    assert_eq!(ana.content(), ben.content());
    assert_eq!(text(&mut ben, &Branch::Main).chars().count(), 3);
}

#[test]
fn main_named_by_its_id_is_main() {
    let (mut ana, creating) = new_compose();
    let by_id = Branch::Id(creating.id);
    let step = ana
        .make_on(HER, 0, &by_id, typing(creating.id, "a"), &AllowAll)
        .expect("nothing holds a new document")
        .clone();
    assert_eq!(step.branch, creating.id);
    let main_heads = ana.main().heads().clone();
    assert_eq!(ana.branch(&by_id).heads(), &main_heads);
    assert_eq!(text(&mut ana, &by_id), text(&mut ana, &Branch::Main));
    assert!(!ana.went_on(&Branch::Main, &by_id));
    let claim = ana
        .claim(HER, 0, &by_id, vec![DotRange::of(step.id)])
        .expect("nothing holds it")
        .clone();
    let held: Vec<Dot> = ana.claims(&Branch::Main).iter().map(|claim| claim.id).collect();
    assert_eq!(held, [claim.id], "a claim on main by its id holds on main");
    assert_eq!(ana.claims(&by_id).len(), 1);
}

#[test]
fn an_empty_replica_makes_nothing_until_the_creating_step_is_here() {
    let mut ben = Replica::new(BEN);
    let no_document = Err(MakeError::NoDocument);
    let typed = ben.make(HIM, 0, Primitives::default(), &AllowAll).map(|_| ());
    assert_eq!(typed, no_document);
    let merged = ben
        .merge(HIM, 0, &Branch::Main, &[Branch::Main], Primitives::default(), &AllowAll)
        .map(|_| ());
    assert_eq!(merged, no_document);
    assert_eq!(ben.claim(HIM, 0, &Branch::Main, vec![]).map(|_| ()), no_document);
    let session = ben.begin_session(HIM, 0, &Branch::Main, body(), 0..0, 0).map(|_| ());
    assert_eq!(session, no_document);
    assert_eq!(
        ben.undo(HIM, 0, &Branch::Main, &AllowAll).map(|_| ()),
        Err(UndoError::Nothing)
    );
    assert_eq!(ben.history().steps().len(), 0);
    assert_eq!(ben.lock_entries().len(), 0);
    assert_eq!(
        MakeError::<std::convert::Infallible>::NoDocument.to_string(),
        "the document's creating step is not here yet"
    );
}

#[test]
fn a_replica_with_a_document_creates_no_second_one() {
    let (mut ana, _) = new_compose();
    let again = ana.create(HER, 0, first_break(), &AllowAll).map(|_| ());
    assert_eq!(again, Err(MakeError::HasDocument));
    assert_eq!(ana.history().steps().len(), 1);
    assert_eq!(
        MakeError::<std::convert::Infallible>::HasDocument.to_string(),
        "the replica has a document already"
    );
}

#[test]
fn steps_that_arrive_before_the_creating_step_wait_for_it() {
    let (mut ana, creating) = new_compose();
    let typed = ana
        .make(HER, 0, typing(creating.id, "a"), &AllowAll)
        .expect("nothing holds a new document")
        .clone();
    let mut ben = Replica::new(BEN);
    let Ok(delivered) = ben.receive(typed.clone(), &AllowAll);
    assert_eq!(delivered, []);
    assert_eq!(ben.history().buffered(), 1);
    let receiving = ben.create(HIM, 0, first_break(), &AllowAll).map(|_| ());
    assert_eq!(receiving, Err(MakeError::HasDocument), "a document is arriving");
    let Ok(delivered) = ben.receive(creating, &AllowAll);
    assert_eq!(delivered.len(), 2);
    assert_eq!(ben.content(), ana.content());
}

#[test]
fn a_second_documents_creating_step_never_mixes_in() {
    let (mut ana, _) = new_compose();
    let (_, other) = {
        let mut ben = Replica::new(BEN);
        let other = ben
            .create(HIM, 0, first_break(), &AllowAll)
            .expect("an empty replica creates a document")
            .clone();
        (ben, other)
    };
    let Ok(delivered) = ana.receive(other, &AllowAll);
    assert_eq!(delivered, []);
    assert_eq!(ana.history().steps().len(), 1);
    assert_eq!(text(&mut ana, &Branch::Main), PARAGRAPH_BREAK.to_string());
}

#[test]
fn a_step_on_a_branch_with_no_heads_here_is_not_made() {
    let (mut ana, _) = new_compose();
    let unknown = Branch::Id(Dot {
        opening: BEN,
        counter: 9,
    });
    let made = ana
        .make_on(HER, 0, &unknown, Primitives::default(), &AllowAll)
        .map(|_| ());
    assert_eq!(made, Err(MakeError::Unstarted), "it would come after nothing");
    let restored = Branch::From([].into());
    let session = ana.begin_session(HER, 0, &restored, body(), 0..0, 0).map(|_| ());
    assert_eq!(session, Err(MakeError::Unstarted));
    assert_eq!(ana.history().steps().len(), 1);
}

/// Refuses every step.
struct RefuseAll;

impl Rights<Primitives> for RefuseAll {
    fn allows(&self, _step: &Step<Primitives>) -> bool {
        false
    }

    fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
        true
    }
}

/// A creating step the rights check refuses is kept but applied nowhere: main has no heads, and no step can be made on
/// it. Rights come with M9, which is to let the author of the creating step make it.
#[test]
fn a_refused_creating_step_leaves_main_with_nothing_to_go_on_from() {
    let mut ana = Replica::new(ANA);
    let creating = ana
        .create(HER, 0, first_break(), &RefuseAll)
        .expect("refused is still made")
        .clone();
    assert!(ana.history().is_refused(creating.id));
    assert!(ana.main().heads().is_empty());
    let made = ana.make(HER, 0, typing(creating.id, "a"), &AllowAll).map(|_| ());
    assert_eq!(made, Err(MakeError::Unstarted));
}

#[test]
fn a_created_replica_opened_again_has_its_creating_step() {
    let (ana, creating) = new_compose();
    let opened = Replica::open(ANA, ana.store().clone(), &AllowAll).expect("her store opens");
    assert_eq!(opened.history().creating_step(), Some(creating.id));
    assert_eq!(opened.content(), ana.content());
}
