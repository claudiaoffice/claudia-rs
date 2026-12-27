use super::*;

const ANA: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 10));
const FLOOD: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 66));

#[test]
fn the_caps_default_to_512_open_and_8_in_their_hello() {
    let caps = ListenerCaps::default();
    assert_eq!((caps.open(), caps.in_hello()), (512, 8));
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
fn caps_within_what_the_system_allows_leave_at_least_one() {
    let caps = ListenerCaps::default();
    let within = |open| (caps.within(open).open(), caps.within(open).in_hello());
    assert_eq!(within(2048), (512, 8));
    assert_eq!(within(128), (128, 8));
    assert_eq!(within(4), (4, 4));
    assert_eq!(within(0), (1, 1));
}

/// Whether the connection was told to make room.
async fn has_to_go(admitted: &mut Admitted) -> bool {
    let told = admitted.in_hello.has_to_go();
    tokio::time::timeout(std::time::Duration::ZERO, told).await.is_ok()
}

/// Must not break: E18.14. The key risk of listening on the network: connections that never say hello keep honest devices
/// out.
#[tokio::test]
async fn must_not_break_one_too_many_in_their_hello_takes_the_place_of_the_one_longest_in_it() {
    let admissions = Admissions::new(ListenerCaps::new(8, 2).unwrap());
    let mut first = admissions.admit(ANA).unwrap();
    let mut second = admissions.admit(ANA).unwrap();
    assert!(!has_to_go(&mut first).await);
    let mut third = admissions.admit(ANA).unwrap();
    assert!(has_to_go(&mut first).await);
    assert!(!has_to_go(&mut second).await && !has_to_go(&mut third).await);
    // One that leaves its hello makes room by itself.
    let Admitted {
        open: _still_open,
        in_hello,
    } = second;
    drop(in_hello);
    let fourth = admissions.admit(ANA).unwrap();
    assert!(!has_to_go(&mut third).await);
    // Also one that came after the one longest in it.
    drop(fourth);
    let _fifth = admissions.admit(ANA).unwrap();
    assert!(!has_to_go(&mut third).await);
}

/// Must not break: E18.14. The key risk of making room: one address opens connections without end, and pushes out the devices
/// that are still saying hello.
#[tokio::test]
async fn must_not_break_an_address_that_floods_the_listener_pushes_out_only_its_own() {
    let admissions = Admissions::new(ListenerCaps::new(100, 4).unwrap());
    let mut anas = admissions.admit(ANA).unwrap();
    let mut flood: Vec<_> = (0..50).map(|_| admissions.admit(FLOOD).unwrap()).collect();
    assert!(!has_to_go(&mut anas).await);
    let mut second = admissions.admit(ANA).unwrap();
    assert!(!has_to_go(&mut anas).await && !has_to_go(&mut second).await);
    let mut stay = Vec::new();
    for (number, connection) in flood.iter_mut().enumerate() {
        if !has_to_go(connection).await {
            stay.push(number);
        }
    }
    assert_eq!(stay, [48, 49], "the last two");
}

/// Of addresses that have as many each, the connection longest in its hello goes.
#[tokio::test]
async fn of_as_many_from_each_address_the_one_longest_in_its_hello_goes() {
    let admissions = Admissions::new(ListenerCaps::new(8, 2).unwrap());
    let mut first = admissions.admit(FLOOD).unwrap();
    let mut second = admissions.admit(ANA).unwrap();
    let mut third = admissions.admit([192, 168, 1, 12].into()).unwrap();
    assert!(has_to_go(&mut first).await);
    assert!(!has_to_go(&mut second).await && !has_to_go(&mut third).await);
}

#[test]
fn a_connection_over_the_cap_on_open_ones_is_refused_until_one_closes() {
    let admissions = Admissions::new(ListenerCaps::new(2, 2).unwrap());
    // Each leaves its hello at once: its room there is dropped with the rest of the pattern.
    let Admitted { open: first, .. } = admissions.admit(ANA).unwrap();
    let Admitted { open: _second, .. } = admissions.admit(ANA).unwrap();
    assert!(admissions.admit(ANA).is_none());
    drop(first);
    assert!(admissions.admit(ANA).is_some());
}

#[tokio::test]
async fn a_refused_connection_takes_no_room() {
    let admissions = Admissions::new(ListenerCaps::new(1, 1).unwrap());
    let mut in_its_hello = admissions.admit(ANA).unwrap();
    assert!(admissions.admit(ANA).is_none());
    assert!(!has_to_go(&mut in_its_hello).await);
}
