use super::*;

#[test]
fn the_caps_default_to_64_open_and_8_in_their_hello() {
    let caps = ListenerCaps::default();
    assert_eq!((caps.open(), caps.in_hello()), (64, 8));
}

#[test]
fn caps_that_would_refuse_every_connection_or_cannot_be_held_are_none() {
    assert_eq!(ListenerCaps::new(0, 0), None);
    assert_eq!(ListenerCaps::new(4, 0), None);
    assert_eq!(ListenerCaps::new(4, 5), None);
    assert_eq!(ListenerCaps::new(Semaphore::MAX_PERMITS + 1, 1), None);
}

#[test]
fn caps_above_zero_with_no_more_in_their_hello_than_open_are_kept() {
    let caps = ListenerCaps::new(4, 4).unwrap();
    assert_eq!((caps.open(), caps.in_hello()), (4, 4));
    assert!(ListenerCaps::new(Semaphore::MAX_PERMITS, 1).is_some());
    assert!(ListenerCaps::new(1, 1).is_some());
}

#[test]
fn a_connection_over_the_cap_in_their_hello_is_refused_until_one_leaves_its_hello() {
    let admissions = Admissions::new(ListenerCaps::new(4, 2).unwrap());
    let first = admissions.admit().unwrap();
    let _second = admissions.admit().unwrap();
    assert_eq!(admissions.admit().unwrap_err(), CapReached::InHello);
    let Admitted {
        open: _still_open,
        in_hello,
    } = first;
    drop(in_hello);
    assert!(admissions.admit().is_ok());
}

#[test]
fn a_connection_over_the_cap_on_open_ones_is_refused_until_one_closes() {
    let admissions = Admissions::new(ListenerCaps::new(2, 2).unwrap());
    // Each leaves its hello at once: its room there is dropped with the rest of the pattern.
    let Admitted { open: first, .. } = admissions.admit().unwrap();
    let Admitted { open: _second, .. } = admissions.admit().unwrap();
    assert_eq!(admissions.admit().unwrap_err(), CapReached::Open);
    drop(first);
    assert!(admissions.admit().is_ok());
}

#[test]
fn a_refused_connection_takes_no_room() {
    let admissions = Admissions::new(ListenerCaps::new(2, 1).unwrap());
    let _in_its_hello = admissions.admit().unwrap();
    assert_eq!(admissions.admit().unwrap_err(), CapReached::InHello);
    // Had the refused one kept its room among the open ones, this would be refused "open".
    assert_eq!(admissions.admit().unwrap_err(), CapReached::InHello);
}
