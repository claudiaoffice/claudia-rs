//! The page in a document that is no text: a made-up one of sheets, so that computes and creates can use it as composes
//! does. Several replicas change it, and what is no page is tried too.
#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_core::replication::{
    AllowAll, AuthorId, Key, OpeningId, Primitive, Primitives, Registers, Replica, Step, Value,
};
use claudia_exchange::{PageMargins, PageOrientation, PageSetup};
use claudia_page::{only_sets_page, page_from_bytes, page_of, page_to_bytes, set_page};
use proptest::prelude::*;

/// A document of three sheets, without any text, and its creating step.
fn sheets() -> (Replica, Step<Primitives>) {
    let mut ana = Replica::new(OpeningId::from_random(1));
    let start = Primitives(vec![Primitive::InsertIds {
        sequence: Key::of_document("sheets"),
        after: None,
        count: 3,
    }]);
    let step = ana.create(AuthorId(1), 0, start, &AllowAll).unwrap().clone();
    (ana, step)
}

/// Another device that has `steps`.
fn device(number: u64, steps: &[&Step<Primitives>]) -> Replica {
    let mut replica = Replica::new(OpeningId::from_random(number.into()));
    for step in steps {
        replica.receive((*step).clone(), &AllowAll).unwrap();
    }
    replica
}

fn page(replica: &Replica) -> PageSetup {
    page_of(replica.content().registers())
}

fn changes(replica: &mut Replica, page: &PageSetup) -> Step<Primitives> {
    let step = set_page(replica.content().registers(), page);
    replica.make(AuthorId(1), 0, step, &AllowAll).unwrap().clone()
}

/// What nobody honest leaves in a document in place of its page.
fn leaves(replica: &mut Replica, value: Option<Value>) -> Step<Primitives> {
    let set = replica.content().registers().setting(Key::of_document("page"), value);
    let step = Primitives(vec![set]);
    replica.make(AuthorId(6), 0, step, &AllowAll).unwrap().clone()
}

fn a5() -> PageSetup {
    PageSetup::new(
        419_528,
        595_276,
        PageOrientation::Portrait,
        PageMargins::default(),
        true,
    )
    .unwrap()
}

fn letter() -> PageSetup {
    let margins = PageMargins {
        top: 1,
        right: 2,
        bottom: 3,
        left: 4,
    };
    PageSetup::new(612_000, 792_000, PageOrientation::Landscape, margins, false).unwrap()
}

#[test]
fn a_document_without_a_page_has_the_default_one_until_somebody_chooses_another() {
    let (mut ana, created) = sheets();
    assert_eq!(page(&ana), PageSetup::default());
    let step = changes(&mut ana, &a5());
    assert_eq!(page(&ana), a5());
    let ben = device(2, &[&created, &step]);
    assert_eq!(page(&ben), a5());
    let sheets = ben.content().id_list(&Key::of_document("sheets")).unwrap();
    assert_eq!(sheets.elements().count(), 3, "nothing else changed");
}

#[test]
fn a_page_that_is_the_documents_already_makes_nothing() {
    let (mut ana, _) = sheets();
    assert_eq!(
        set_page(ana.content().registers(), &PageSetup::default()),
        Primitives::default()
    );
    changes(&mut ana, &a5());
    assert_eq!(set_page(ana.content().registers(), &a5()), Primitives::default());
    changes(&mut ana, &PageSetup::default());
    assert_eq!(page(&ana), PageSetup::default(), "and back");
}

#[test]
fn of_two_pages_chosen_at_once_every_device_has_the_same_whole_one() {
    let (mut ana, created) = sheets();
    let mut cem = device(3, &[&created]);
    let hers = changes(&mut ana, &a5());
    let his = changes(&mut cem, &letter());
    ana.receive(his.clone(), &AllowAll).unwrap();
    cem.receive(hers.clone(), &AllowAll).unwrap();
    let later = device(4, &[&created, &his, &hers]);
    assert_eq!(page(&ana), page(&cem));
    assert_eq!(page(&ana), page(&later));
    assert!([a5(), letter()].contains(&page(&ana)));
}

/// Must not break: E18.10. The key risk of the page: a page that can't be printed comes from a dishonest device, and the
/// devices print different pages or none.
#[test]
fn must_not_break_what_is_no_page_reads_as_the_default_one_on_every_device_and_can_be_replaced() {
    let json = |text: &str| Some(Value::Bytes(text.as_bytes().to_vec()));
    let no_room = r#"{"short_side":300000,"long_side":400000,"orientation":"portrait","margins":{"top":0,"right":290000,"bottom":0,"left":0},"page_numbers":false}"#;
    for bad in [
        json(no_room),
        json(&no_room.replace("300000", "3")),
        json(&no_room.replace("300000", "300000.5")),
        json(&no_room.replace("portrait", "standing")),
        json("{}"),
        json(""),
        Some(Value::Text("a4".to_owned())),
        None,
    ] {
        let (mut ana, created) = sheets();
        let hers = changes(&mut ana, &a5());
        let mut mallory = device(6, &[&created, &hers]);
        let step = leaves(&mut mallory, bad.clone());
        ana.receive(step.clone(), &AllowAll).unwrap();
        let cem = device(3, &[&created, &hers, &step]);
        assert_eq!(page(&ana), PageSetup::default(), "{bad:?}");
        assert_eq!(page(&cem), page(&ana), "{bad:?}");
        changes(&mut ana, &letter());
        assert_eq!(page(&ana), letter(), "{bad:?}");
    }
}

#[test]
fn the_default_page_can_be_chosen_in_place_of_what_is_no_page() {
    let (mut ana, _) = sheets();
    leaves(&mut ana, Some(Value::Integer(4)));
    let step = changes(&mut ana, &PageSetup::default());
    assert!(only_sets_page(&step.payload), "it is in the document now");
}

#[test]
fn a_page_with_fields_of_a_newer_claudia_is_read_and_one_of_more_than_4_kb_is_not() {
    let bytes = String::from_utf8(page_to_bytes(&a5())).unwrap();
    let with = |filler: usize| {
        let bleed = "b".repeat(filler);
        bytes.replacen('{', &format!(r#"{{"bleed":"{bleed}","#), 1).into_bytes()
    };
    let beside = with(0).len();
    assert_eq!(page_from_bytes(&with(4096 - beside)), Some(a5()));
    assert_eq!(page_from_bytes(&with(4097 - beside)), None);
}

#[test]
fn only_a_step_that_sets_the_page_and_nothing_else_only_sets_the_page() {
    let none = Registers::default();
    let page = || set_page(&none, &a5()).0;
    let name = || none.setting(Key::of_document("name"), None);
    let of_a_thing = {
        let (_, created) = sheets();
        none.setting(Key::of(created.id, "page"), None)
    };
    assert!(only_sets_page(&Primitives(page())));
    assert!(!only_sets_page(&Primitives::default()), "as a merge");
    assert!(!only_sets_page(&Primitives(vec![name()])));
    assert!(!only_sets_page(&Primitives(vec![of_a_thing])));
    assert!(!only_sets_page(&Primitives([page(), vec![name()]].concat())));
}

fn any_page() -> impl Strategy<Value = PageSetup> {
    let side = || 170_000_u32..3_000_000;
    let margins = proptest::array::uniform4(0_u32..70_000);
    (side(), side(), any::<bool>(), margins, any::<bool>()).prop_map(|(width, height, lies, sides, numbers)| {
        let [top, right, bottom, left] = sides;
        let orientation = if lies {
            PageOrientation::Landscape
        } else {
            PageOrientation::Portrait
        };
        let margins = PageMargins {
            top,
            right,
            bottom,
            left,
        };
        PageSetup::new(width, height, orientation, margins, numbers).unwrap()
    })
}

proptest! {
    #[test]
    fn a_page_comes_back_as_it_was_kept(page in any_page()) {
        prop_assert_eq!(page_from_bytes(&page_to_bytes(&page)), Some(page));
    }

    /// Three devices change the page, sound or not, and take in what the others did in any order.
    #[test]
    fn replicas_that_change_the_page_at_random_end_with_the_same_page(
        made in proptest::collection::vec((0_usize..3, proptest::option::of(any_page()), any::<bool>()), 1..12),
        order in any::<u64>(),
    ) {
        let (ana, created) = sheets();
        let mut devices = [ana, device(2, &[&created]), device(3, &[&created])];
        let mut steps: Vec<Step<Primitives>> = Vec::new();
        for (who, page, shared) in made {
            if let Some(page) = page {
                let change = set_page(devices[who].content().registers(), &page);
                if !change.0.is_empty() {
                    steps.push(devices[who].make(AuthorId(1), 0, change, &AllowAll).unwrap().clone());
                }
            } else {
                steps.push(leaves(&mut devices[who], Some(Value::Integer(0))));
            }
            if shared {
                for step in &steps {
                    devices[(who + 1) % 3].receive(step.clone(), &AllowAll).unwrap();
                }
            }
        }
        for (number, device) in (0_u32..).zip(&mut devices) {
            let mut others = steps.clone();
            let turn = usize::try_from(order.rotate_right(number * 16) & 0xff).unwrap() % others.len().max(1);
            others.rotate_left(turn);
            for step in others {
                device.receive(step, &AllowAll).unwrap();
            }
        }
        prop_assert_eq!(page(&devices[0]), page(&devices[1]));
        prop_assert_eq!(page(&devices[0]), page(&devices[2]));
    }
}
