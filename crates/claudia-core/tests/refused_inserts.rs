//! What a refused step inserted counts as inserted and deleted at once, whatever it was (D3197): words, rows and columns, a
//! picture, a move, a split. What others built on it in good faith keeps its place, and nothing of the refused step shows,
//! where it is judged again as where it was refused from the start.

mod document;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, LockEntry, OpeningId, PARAGRAPH_BREAK, PositionKey, Primitive,
    Primitives, Replica, Rights, Sequence, Step, Value,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const CAROL: OpeningId = OpeningId::from_random(0xca11);
const HER: AuthorId = AuthorId(1);
const HIM: AuthorId = AuthorId(2);

/// Refuses all Ben made.
struct WithoutBen;

impl Rights<Primitives> for WithoutBen {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.author != HIM
    }

    fn allows_lock(&self, entry: &LockEntry) -> bool {
        entry.author != HIM
    }
}

/// Ana's and Ben's replicas of one document; what one makes, the other has at once.
struct Pair {
    ana: Replica,
    ben: Replica,
}

impl Pair {
    fn new() -> Self {
        Self {
            ana: document::replica(ANA),
            ben: document::replica(BEN),
        }
    }

    fn ana_makes(&mut self, primitives: Vec<Primitive>) -> Step<Primitives> {
        let step = make(&mut self.ana, HER, primitives);
        let Ok(_) = self.ben.receive(step.clone(), &AllowAll);
        step
    }

    fn ben_makes(&mut self, primitives: Vec<Primitive>) -> Step<Primitives> {
        let step = make(&mut self.ben, HIM, primitives);
        let Ok(_) = self.ana.receive(step.clone(), &AllowAll);
        step
    }

    /// Ana's replica once Ben is refused, the same as one that refused him from the start.
    fn without_ben(mut self) -> Replica {
        assert!(self.ana.judge_again(&WithoutBen));
        let mut carol = Replica::new(CAROL);
        for step in self.ana.history().steps() {
            let Ok(_) = carol.receive(step.clone(), &WithoutBen);
        }
        assert_eq!(carol.content(), self.ana.content());
        assert_eq!(carol.main().heads(), self.ana.main().heads());
        self.ana
    }
}

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a step that is not made is the failure wanted"
)]
fn make(replica: &mut Replica, author: AuthorId, primitives: Vec<Primitive>) -> Step<Primitives> {
    let made = replica.make(author, 0, Primitives(primitives), &AllowAll);
    made.expect("nothing holds what it touches").clone()
}

fn body() -> Key {
    Key::of_document("body")
}

fn text(replica: &Replica) -> String {
    replica.content().text(&body()).map_or_default(Sequence::text)
}

fn typing(replica: &Replica, position: Option<usize>, typed: &str) -> Primitive {
    let after = position.and_then(|position| replica.content().text(&body())?.id_at(position));
    Primitive::Insert {
        sequence: body(),
        after,
        text: typed.to_owned(),
    }
}

fn insert_ids(sequence: &Key, after: Option<Dot>, count: u32) -> Primitive {
    Primitive::InsertIds {
        sequence: sequence.clone(),
        after,
        count,
    }
}

fn visible_ids(replica: &Replica, list: &Key) -> Vec<Dot> {
    let Some(ids) = replica.content().id_list(list) else {
        return Vec::new();
    };
    (0..ids.len()).filter_map(|position| ids.id_at(position)).collect()
}

fn set(replica: &Replica, thing: Dot, property: &str, value: Value) -> Primitive {
    let registers = replica.content().registers();
    registers.setting(Key::of(thing, property), Some(value))
}

fn value<'a>(replica: &'a Replica, thing: Dot, property: &str) -> Option<&'a Value> {
    replica.content().registers().value(&Key::of(thing, property))
}

#[test]
fn rows_and_columns_beside_refused_ones_keep_their_place() {
    for list in ["rows", "columns"] {
        let list = Key::of_document(list);
        let mut pair = Pair::new();
        let above = pair.ana_makes(vec![insert_ids(&list, None, 1)]);
        let below = pair.ana_makes(vec![insert_ids(&list, Some(above.id), 1)]);
        let his = pair.ben_makes(vec![insert_ids(&list, Some(above.id), 2)]);
        let between = pair.ana_makes(vec![insert_ids(&list, Some(his.id), 1)]);
        let after = pair.ana_makes(vec![insert_ids(&list, Some(his.last()), 1)]);
        assert_eq!(
            visible_ids(&pair.ana, &list),
            [above.id, his.id, between.id, his.last(), after.id, below.id]
        );
        let ana = pair.without_ben();
        assert_eq!(visible_ids(&ana, &list), [above.id, between.id, after.id, below.id]);
    }
}

#[test]
fn a_refused_table_goes_with_what_others_wrote_in_it_and_its_cells_hold_nothing_of_his() {
    let rows = Key::of_document("rows");
    let mut pair = Pair::new();
    let row = pair.ben_makes(vec![insert_ids(&rows, None, 1)]).id;
    let his = set(&pair.ben, row, "cell", Value::Integer(1));
    pair.ben_makes(vec![his]);
    let hers = set(&pair.ana, row, "note", Value::Integer(2));
    pair.ana_makes(vec![hers]);
    let ana = pair.without_ben();
    assert_eq!(visible_ids(&ana, &rows), []);
    assert_eq!(value(&ana, row, "cell"), None);
}

/// A row Ben removed is there again: only what he inserted counts, and as deleted.
#[test]
fn a_row_a_refused_step_removed_is_there() {
    let rows = Key::of_document("rows");
    let mut pair = Pair::new();
    let row = pair.ana_makes(vec![insert_ids(&rows, None, 1)]).id;
    pair.ben_makes(vec![Primitive::DeleteIds {
        sequence: rows.clone(),
        ranges: vec![DotRange::of(row)],
    }]);
    let ana = pair.without_ben();
    assert_eq!(visible_ids(&ana, &rows), [row]);
}

/// A picture is an id in the list of objects, with its frame and place in registers. Ana moved Ben's: it is gone all the
/// same, as the list says which pictures there are.
#[test]
fn a_refused_picture_is_gone_though_somebody_moved_it() {
    let objects = Key::of_document("objects");
    let mut pair = Pair::new();
    let picture = pair.ben.history().version_vector().last(BEN) + 1;
    let picture = Dot {
        opening: BEN,
        counter: picture,
    };
    let place = PositionKey::between(None, None, BEN, 1).remove(0);
    pair.ben_makes(vec![
        insert_ids(&objects, None, 1),
        set(&pair.ben, picture, "place", Value::Position(place.clone())),
        set(&pair.ben, picture, "frame", Value::Integer(1)),
    ]);
    let later = PositionKey::between(Some(&place), None, ANA, 1).remove(0);
    let moved = set(&pair.ana, picture, "place", Value::Position(later));
    pair.ana_makes(vec![moved]);
    let hers = pair.ana_makes(vec![insert_ids(&objects, Some(picture), 1)]);
    let ana = pair.without_ben();
    assert_eq!(visible_ids(&ana, &objects), [hers.id]);
    assert_eq!(value(&ana, picture, "frame"), None);
    assert_eq!(
        ana.content().registers().ordered("place"),
        [picture],
        "her move stands: whoever lists by place reads the list of objects too"
    );
}

/// Moving words is a delete and an insert: refused, they stand where they were, and what others typed in the moved copy stays.
#[test]
fn words_a_refused_step_moved_stand_where_they_were() {
    let mut pair = Pair::new();
    let typed = pair.ana_makes(vec![typing(&pair.ana, None, "one two")]);
    let to_the_end = typing(&pair.ben, Some(6), "one");
    pair.ben_makes(vec![
        Primitive::Delete {
            sequence: body(),
            ranges: vec![DotRange {
                opening: ANA,
                first: typed.id.counter,
                last: typed.id.counter + 2,
            }],
        },
        to_the_end,
    ]);
    assert_eq!(text(&pair.ana), " twoone");
    pair.ana_makes(vec![typing(&pair.ana, Some(4), "X")]);
    assert_eq!(text(&pair.ana), " twooXne");
    assert_eq!(text(&pair.without_ben()), "one twoX");
}

/// Ben split a paragraph and Ana typed on both sides of his break: one paragraph again, with all of hers.
#[test]
fn a_paragraph_a_refused_step_split_is_one_again() {
    let mut pair = Pair::new();
    pair.ana_makes(vec![typing(&pair.ana, None, &format!("{PARAGRAPH_BREAK}onetwo"))]);
    pair.ben_makes(vec![typing(&pair.ben, Some(3), &PARAGRAPH_BREAK.to_string())]);
    pair.ana_makes(vec![typing(&pair.ana, Some(4), "2")]);
    pair.ana_makes(vec![typing(&pair.ana, Some(3), "1")]);
    let split = format!("{PARAGRAPH_BREAK}one1{PARAGRAPH_BREAK}2two");
    assert_eq!(text(&pair.ana), split);
    assert_eq!(text(&pair.without_ben()), format!("{PARAGRAPH_BREAK}one12two"));
}

/// Ana set a value over Ben's, which was set over her first. Without Ben, hers was set over her own: nobody lost, and her
/// undo gives back her first, never his.
#[test]
fn an_undo_never_brings_a_refused_value_back() {
    let thing = Dot {
        opening: ANA,
        counter: 1,
    };
    let mut pair = Pair::new();
    for (by_ben, number) in [(false, 1), (true, 2), (true, 3), (false, 4)] {
        let primitive = set(&pair.ana, thing, "colour", Value::Integer(number));
        if by_ben {
            pair.ben_makes(vec![primitive]);
        } else {
            pair.ana_makes(vec![primitive]);
        }
    }
    let mut ana = pair.without_ben();
    assert_eq!(value(&ana, thing, "colour"), Some(&Value::Integer(4)));
    let register = ana.content().registers().get(&Key::of(thing, "colour"));
    assert_eq!(register.map(|register| register.losers().count()), Some(0));
    assert!(ana.undo(HER, 0, &Branch::Main, &WithoutBen).is_ok());
    assert_eq!(value(&ana, thing, "colour"), Some(&Value::Integer(1)));
}

/// Ben merged his branch, Ana typed in what it brought in, and Carol merged the same branch at once. Without Ben, Carol's
/// merge brings it in, and Ana's word stands in it, in whatever order the two came.
#[test]
fn what_was_typed_in_a_refused_merge_stands_once_another_merge_brings_it_in() {
    let mut pair = Pair::new();
    pair.ana_makes(vec![typing(&pair.ana, None, "hello world")]);
    let from = Branch::From(pair.ana.main().heads().clone());
    let apart = typing(&pair.ana, Some(4), " red");
    let Ok(apart) = pair.ana.make_on(HER, 0, &from, Primitives(vec![apart]), &AllowAll) else {
        unreachable!("nothing is held");
    };
    let branch = Branch::Id(apart.id);
    let mut carol = document::replica(CAROL);
    for step in pair.ana.history().steps() {
        let Ok(_) = pair.ben.receive(step.clone(), &AllowAll);
        let Ok(_) = carol.receive(step.clone(), &AllowAll);
    }
    let merge = |replica: &mut Replica, author| {
        let merged = replica.merge(
            author,
            0,
            &Branch::Main,
            std::slice::from_ref(&branch),
            Primitives::default(),
            &AllowAll,
        );
        merged.map_or_else(|_| unreachable!("nothing is held"), Step::clone)
    };
    let his = merge(&mut pair.ben, HIM);
    let hers = merge(&mut carol, AuthorId(3));
    let Ok(_) = pair.ana.receive(his.clone(), &AllowAll);
    let typed = pair.ana_makes(vec![typing(&pair.ana, Some(6), "RE")]);
    assert_eq!(text(&pair.ana), "hello rREed world");
    let made: Vec<Step<Primitives>> = pair.ana.history().steps().to_vec();
    let texts = [[&his, &typed, &hers], [&his, &hers, &typed], [&hers, &his, &typed]].map(|order| {
        let mut replica = Replica::new(OpeningId::from_random(0xd0a));
        for step in made.iter().filter(|step| **step != his && **step != typed).chain(order) {
            let Ok(_) = replica.receive(step.clone(), &WithoutBen);
        }
        text(&replica)
    });
    assert_eq!(texts, ["hello rREed world"; 3]);
}

/// Ana typed in what only Ben's merge had brought in, and something else before. Without Ben her words there have no place,
/// and Ctrl-Z goes on to what she did before.
#[test]
fn an_undo_goes_past_words_that_lost_their_place() {
    let mut pair = Pair::new();
    pair.ana_makes(vec![typing(&pair.ana, None, "hello")]);
    let from = Branch::From(pair.ben.main().heads().clone());
    let apart = typing(&pair.ben, Some(4), " red");
    let Ok(apart) = pair.ben.make_on(HIM, 0, &from, Primitives(vec![apart]), &AllowAll) else {
        unreachable!("nothing is held");
    };
    let branch = Branch::Id(apart.id);
    pair.ana_makes(vec![typing(&pair.ana, Some(4), "!")]);
    let merged = pair
        .ben
        .merge(HIM, 0, &Branch::Main, &[branch], Primitives::default(), &AllowAll);
    assert!(merged.is_ok());
    for step in pair.ben.history().steps() {
        let Ok(_) = pair.ana.receive(step.clone(), &AllowAll);
    }
    let at = text(&pair.ana).find("red");
    pair.ana_makes(vec![typing(&pair.ana, at, "RE")]);
    let mut ana = pair.without_ben();
    assert_eq!(text(&ana), "hello!");
    let undone = ana.undo(HER, 0, &Branch::Main, &WithoutBen);
    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(text(&ana), "hello");
}

/// Ben set the value on his branch and merged it: without him neither is on main, and Ana's undo gives back what was there
/// before him.
#[test]
fn an_undo_never_brings_back_a_refused_value_of_a_merged_branch() {
    let thing = Dot {
        opening: ANA,
        counter: 1,
    };
    let mut pair = Pair::new();
    let first = set(&pair.ana, thing, "colour", Value::Integer(1));
    pair.ana_makes(vec![first]);
    let from = Branch::From(pair.ben.main().heads().clone());
    let his = set(&pair.ben, thing, "colour", Value::Integer(2));
    let Ok(apart) = pair.ben.make_on(HIM, 0, &from, Primitives(vec![his]), &AllowAll) else {
        unreachable!("nothing is held");
    };
    let branch = Branch::Id(apart.id);
    pair.ben_makes(vec![typing(&pair.ben, None, "x")]);
    let merged = pair
        .ben
        .merge(HIM, 0, &Branch::Main, &[branch], Primitives::default(), &AllowAll);
    assert!(merged.is_ok());
    for step in pair.ben.history().steps() {
        let Ok(_) = pair.ana.receive(step.clone(), &AllowAll);
    }
    assert_eq!(value(&pair.ana, thing, "colour"), Some(&Value::Integer(2)));
    let hers = set(&pair.ana, thing, "colour", Value::Integer(3));
    pair.ana_makes(vec![hers]);
    let mut ana = pair.without_ben();
    assert!(ana.undo(HER, 0, &Branch::Main, &WithoutBen).is_ok());
    assert_eq!(value(&ana, thing, "colour"), Some(&Value::Integer(1)));
}

/// Ana deleted her "ab" on main and her "cd", which only Ben's merge had brought in, at once. Without Ben her undo brings back
/// what is there.
#[test]
fn an_undo_brings_back_the_part_of_a_delete_that_is_there() {
    let mut pair = Pair::new();
    let typed = pair.ana_makes(vec![typing(&pair.ana, None, "ab")]);
    let from = Branch::From(pair.ana.main().heads().clone());
    let apart = typing(&pair.ana, Some(1), "cd");
    let Ok(apart) = pair.ana.make_on(HER, 0, &from, Primitives(vec![apart]), &AllowAll) else {
        unreachable!("nothing is held");
    };
    let (branch, last) = (Branch::Id(apart.id), apart.last().counter);
    let Ok(_) = pair.ben.receive(apart.clone(), &AllowAll);
    pair.ben_makes(vec![typing(&pair.ben, None, "x")]);
    let merged = pair
        .ben
        .merge(HIM, 0, &Branch::Main, &[branch], Primitives::default(), &AllowAll);
    let merged = merged.map_or_else(|_| unreachable!("nothing is held"), Step::clone);
    let Ok(_) = pair.ana.receive(merged, &AllowAll);
    assert_eq!(text(&pair.ana), "xabcd");
    pair.ana_makes(vec![Primitive::Delete {
        sequence: body(),
        ranges: vec![DotRange {
            opening: ANA,
            first: typed.id.counter,
            last,
        }],
    }]);
    let mut ana = pair.without_ben();
    assert_eq!(text(&ana), "");
    assert!(ana.undo(HER, 0, &Branch::Main, &WithoutBen).is_ok());
    assert_eq!(text(&ana), "ab");
}
