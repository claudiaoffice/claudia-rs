use claudia_core::replication::OpeningId;

use super::*;

const WINDOW: WindowId = WindowId(1);
const OTHER: WindowId = WindowId(2);

fn dot(counter: u64) -> Dot {
    Dot {
        opening: OpeningId::from_random(5),
        counter,
    }
}

fn provisional(session: u64, local: u64) -> WindowCharId {
    WindowCharId::Provisional(ProvisionalId { session, local })
}

#[test]
fn a_real_id_is_its_dot_for_every_window() {
    let door = ProvisionalIdDoor::default();
    assert_eq!(
        door.resolve(OTHER, WindowCharId::Real(dot(3)), false),
        Some(SessionChar::Dot(dot(3)))
    );
}

#[test]
fn a_provisional_id_of_the_live_session_is_a_local_number_for_its_window_only() {
    let mut door = ProvisionalIdDoor::default();
    door.began();
    assert_eq!(
        door.resolve(WINDOW, provisional(1, 4), true),
        Some(SessionChar::Local(4))
    );
    assert_eq!(door.resolve(OTHER, provisional(1, 4), false), None, "another window's");
    assert_eq!(
        door.resolve(WINDOW, provisional(2, 1), true),
        None,
        "a session not begun"
    );
    assert_eq!(door.name(SessionChar::Local(4)), provisional(1, 4));
    assert_eq!(door.name(SessionChar::Dot(dot(2))), WindowCharId::Real(dot(2)));
}

#[test]
fn a_provisional_id_of_an_ended_session_is_the_dot_it_became_until_a_later_session_is_named() {
    let mut door = ProvisionalIdDoor::default();
    door.began();
    let (session, named) = door.ended(WINDOW, vec![(1, dot(10)), (2, dot(11)), (4, dot(12))]);
    assert_eq!(session, 1);
    assert_eq!(
        named,
        [
            ProvisionalName {
                from: 1,
                to: dot(10),
                count: 2
            },
            ProvisionalName {
                from: 4,
                to: dot(12),
                count: 1
            },
        ]
    );
    assert_eq!(
        door.resolve(WINDOW, provisional(1, 2), false),
        Some(SessionChar::Dot(dot(11)))
    );
    assert_eq!(
        door.resolve(WINDOW, provisional(1, 3), false),
        None,
        "typed and deleted again"
    );
    assert_eq!(door.resolve(OTHER, provisional(1, 2), false), None, "another window's");
    door.named(WINDOW, provisional(1, 2));
    assert_eq!(
        door.resolve(WINDOW, provisional(1, 2), false),
        Some(SessionChar::Dot(dot(11))),
        "not a later one"
    );
    door.began();
    assert_eq!(
        door.resolve(WINDOW, provisional(2, 1), true),
        Some(SessionChar::Local(1))
    );
    assert_eq!(
        door.resolve(WINDOW, provisional(1, 2), true),
        Some(SessionChar::Dot(dot(11))),
        "resolving forgets nothing"
    );
    door.named(OTHER, provisional(2, 1));
    door.named(WINDOW, WindowCharId::Real(dot(3)));
    assert_eq!(
        door.resolve(WINDOW, provisional(1, 2), true),
        Some(SessionChar::Dot(dot(11))),
        "a real id is no later session"
    );
    door.named(WINDOW, provisional(2, 1));
    assert_eq!(
        door.resolve(WINDOW, provisional(1, 2), true),
        None,
        "forgotten once a later one is named"
    );
}

#[test]
fn names_run_on_only_where_local_numbers_and_dots_both_run_on() {
    let other = Dot {
        opening: OpeningId::from_random(6),
        counter: 11,
    };
    assert_eq!(
        runs(&[(1, dot(10)), (2, other), (3, dot(12)), (4, dot(14))]),
        [
            ProvisionalName {
                from: 1,
                to: dot(10),
                count: 1
            },
            ProvisionalName {
                from: 2,
                to: other,
                count: 1
            },
            ProvisionalName {
                from: 3,
                to: dot(12),
                count: 1
            },
            ProvisionalName {
                from: 4,
                to: dot(14),
                count: 1
            },
        ]
    );
}

#[test]
fn a_forgotten_window_resolves_none_of_its_ended_sessions() {
    let mut door = ProvisionalIdDoor::default();
    door.began();
    door.ended(WINDOW, vec![(1, dot(10))]);
    door.forget(WINDOW);
    assert_eq!(door.resolve(WINDOW, provisional(1, 1), false), None);
}
