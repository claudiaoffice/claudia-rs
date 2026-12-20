use claudia_core::replication::{AllowAll, Dot, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives};

use super::*;

const ANA: AuthorId = AuthorId(1);

fn insert(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after,
        text: text.to_owned(),
    }])
}

/// H is main's heads with the last dot of each of this author's steps pending on main (D3120), and nothing else: not
/// a step of this author on another branch, which is no head of main nor pending on it.
#[test]
fn the_offline_heads_leave_out_this_authors_steps_on_other_branches() {
    let mut replica = Replica::new(OpeningId::from_random(1));
    let created = replica
        .create(ANA, 0, insert(None, &PARAGRAPH_BREAK.to_string()), &AllowAll)
        .expect("an empty replica creates")
        .id;
    let hi = replica
        .make(ANA, 0, insert(Some(created), "Hi"), &AllowAll)
        .expect("nothing holds it")
        .id;
    let elsewhere = Branch::From(replica.main().heads().clone());
    replica
        .make_on(ANA, 0, &elsewhere, insert(Some(hi), "!"), &AllowAll)
        .expect("nothing holds it");
    let sessions = Sessions::new(ANA, Key::of_document("text"), 3);
    let main_heads = replica.main().heads().clone();
    assert_eq!(sessions.offline_heads(&mut replica), main_heads);
}
