//! Three authors type and delete in one text at random, then undo all they did and redo it all (D3031): an undo
//! hides only characters its author inserted, everything undone leaves the text empty, and everything redone brings
//! it back as it was.

use std::collections::BTreeSet;

use claudia_core::replication::{AllowAll, AuthorId, Branch, Dot, OpeningId, Replica};
use proptest::prelude::*;

use super::{body, delete, pass_on, text, typing};

const OPENINGS: [OpeningId; 3] = [
    OpeningId::from_random(0xa11a),
    OpeningId::from_random(0xbe11),
    OpeningId::from_random(0xce11),
];

/// The author of replica number `number`.
fn author(number: usize) -> AuthorId {
    AuthorId(u64::try_from(number).unwrap_or_default())
}

#[derive(Debug, Clone)]
enum Edit {
    /// Author `by` types at a position drawn from `at`.
    Type { by: usize, at: usize },
    /// Author `by` deletes up to three characters from a position drawn from `at`.
    Delete { by: usize, at: usize },
    /// Everyone receives what everyone has.
    Sync,
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        3 => (0..3_usize, any::<usize>()).prop_map(|(by, at)| Edit::Type { by, at }),
        2 => (0..3_usize, any::<usize>()).prop_map(|(by, at)| Edit::Delete { by, at }),
        1 => Just(Edit::Sync),
    ]
}

fn sync(replicas: &mut [Replica]) {
    for from in 0..replicas.len() {
        for to in 0..replicas.len() {
            if from != to {
                let source = replicas[from].clone();
                pass_on(&source, &mut replicas[to]);
            }
        }
    }
}

/// The visible characters of the body, by dot.
fn visible(replica: &Replica) -> BTreeSet<Dot> {
    let Some(text) = replica.content().text(&body()) else {
        return BTreeSet::new();
    };
    (0..text.len()).filter_map(|position| text.id_at(position)).collect()
}

/// Author number `number` undoes, or redoes, all it can.
fn reverse_all(replica: &mut Replica, number: usize, redo: bool) {
    loop {
        let reversed = if redo {
            replica.redo(author(number), 0, &Branch::Main, &AllowAll)
        } else {
            replica.undo(author(number), 0, &Branch::Main, &AllowAll)
        };
        if reversed.is_err() {
            return;
        }
    }
}

fn play(edits: &[Edit]) -> Vec<Replica> {
    let mut replicas: Vec<Replica> = OPENINGS
        .iter()
        .map(|&opening| crate::document::replica(opening))
        .collect();
    for edit in edits {
        match *edit {
            Edit::Type { by, at } => {
                let replica = &mut replicas[by];
                let length = text(replica).chars().count();
                let insert = typing(replica, (at % (length + 1)).checked_sub(1), "xy");
                super::make(replica, author(by), vec![insert]);
            }
            Edit::Delete { by, at } => {
                let replica = &mut replicas[by];
                let length = text(replica).chars().count();
                if length > 0 {
                    let first = at % length;
                    delete(replica, author(by), first, (first + 2).min(length - 1));
                }
            }
            Edit::Sync => sync(&mut replicas),
        }
    }
    sync(&mut replicas);
    replicas
}

proptest! {
    #[test]
    fn undoing_everything_empties_the_text_and_redoing_it_brings_it_back(
        edits in prop::collection::vec(edit(), 0..40),
    ) {
        let mut replicas = play(&edits);
        let before = text(&replicas[0]);
        for number in 0..OPENINGS.len() {
            let shown = visible(&replicas[number]);
            reverse_all(&mut replicas[number], number, false);
            let hidden: Vec<Dot> = shown.difference(&visible(&replicas[number])).copied().collect();
            prop_assert!(hidden.iter().all(|dot| dot.opening == OPENINGS[number]), "only my characters go");
            sync(&mut replicas);
        }
        prop_assert_eq!(text(&replicas[0]), "");
        for number in 0..OPENINGS.len() {
            reverse_all(&mut replicas[number], number, true);
            sync(&mut replicas);
        }
        for replica in &replicas {
            prop_assert_eq!(text(replica), before.clone());
            prop_assert_eq!(replica.content(), replicas[0].content());
        }
    }
}
