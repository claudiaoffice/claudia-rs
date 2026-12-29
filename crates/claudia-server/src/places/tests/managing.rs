//! What the person does with places (D3215), and what the diallers find at their addresses.

use super::crossing::places_connected;
use super::*;

/// Whether `future` is done at once.
async fn at_once<T>(future: impl Future<Output = T>) -> Option<T> {
    tokio::time::timeout(Duration::ZERO, future).await.ok()
}

fn address(typed: &str) -> DeviceAddress {
    DeviceAddress::typed(typed).unwrap()
}

/// Ben's device tells its tags on a new connection Ana dialled.
async fn connected_again(ana: &Side, ben: &Side) -> Joined {
    let mut joined = Joined::new(ana, ben, ben.as_place()).unwrap();
    joined.settle([ana, ben]).await;
    joined
}

#[tokio::test]
async fn a_place_is_called_as_the_person_says_on_this_device_only() {
    let (ana, ben, mut joined) = places_connected().await;
    let budget = ana.sends(2, "Budget", &SendTo::Place(ben.id()));
    ana.places.rename(ben.id(), " Ben at\nhome ").unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!(ana.place().name, "Ben at home");
    assert_eq!(ana.places.shown().borrow().sent[0].to, "Ben at home");
    assert_eq!(ben.places.shown().borrow().device.name, "Ben's laptop");
    // Ben's device has another name now, which Ana's own goes before.
    assert!(ben.places.rename_this_device("Ben's desktop"));
    joined.settle([&ana, &ben]).await;
    assert_eq!(ana.place().name, "Ben at home");
    assert_eq!(ben.places.shown().borrow().device.name, "Ben's desktop");
    drop(joined);
    let _joined = connected_again(&ana, &ben).await;
    assert_eq!(ana.places.shown().borrow().sent[0].to, "Ben at home");
    ana.places.take_back(budget).unwrap();
    let again = Places::open(&ana.folder).unwrap();
    assert_eq!(again.shown().borrow().places[0].name, "Ben at home", "after a restart");
    // Without a name of the person's own, it is called as it calls itself: also when they type just that.
    for typed in ["", "Ben's desktop"] {
        ana.places.rename(ben.id(), "Ben at home").unwrap();
        ana.places.rename(ben.id(), typed).unwrap();
        assert_eq!(ana.place().name, "Ben's desktop");
    }
    assert!(ben.places.rename_this_device("Ben's third"));
    assert_eq!(ana.places.rename(DeviceId([1; 32]), "x"), Err(PlaceRefusal::NoPlace));
}

#[tokio::test]
async fn a_new_name_of_this_device_reaches_its_places_and_outlives_a_restart() {
    let (ana, ben, mut joined) = places_connected().await;
    let before = std::fs::read_to_string(ben.folder.join("device.toml")).unwrap();
    assert!(!ben.places.rename_this_device(" \n"), "that is no name");
    assert!(ben.places.rename_this_device("Ben's desktop"));
    joined.settle([&ana, &ben]).await;
    assert_eq!(ana.place().name, "Ben's desktop");
    let again = Places::open(&ben.folder).unwrap();
    assert_eq!(
        again.this_device(),
        ThisDevice {
            id: ben.id(),
            name: "Ben's desktop".into()
        }
    );
    let key = |text: &str| text.lines().find(|line| line.starts_with("key")).map(str::to_owned);
    let after = std::fs::read_to_string(ben.folder.join("device.toml")).unwrap();
    assert_eq!(key(&before), key(&after));
    // The file is gone: the name holds until claudia stops.
    std::fs::remove_file(ben.folder.join("device.toml")).unwrap();
    assert!(ben.places.rename_this_device("Ben's third"));
    assert_eq!(ben.places.this_device().name, "Ben's third");
}

/// Must not break: E18.14. The key risk of the list of places: after a restart, it says nothing of what both have, or takes an
/// empty connection for a place that has nothing any more.
#[tokio::test]
async fn must_not_break_the_documents_both_have_are_known_also_while_the_place_is_away() {
    let (ana, ben, joined) = places_connected().await;
    let thesis = [document(1).to_string()];
    assert_eq!((ana.place().state, &ana.place().documents[..]), ("online", &thesis[..]));
    drop(joined);
    assert_eq!(
        (ana.place().state, &ana.place().documents[..]),
        ("offline", &thesis[..])
    );
    let fresh = Joined::new(&ana, &ben, ben.as_place()).unwrap();
    // Its own documents changed before the other end said anything.
    let link = fresh.ends[0].link.as_ref().unwrap();
    link.own_documents_changed(BTreeSet::new());
    assert_eq!(
        (ana.place().state, &ana.place().documents[..]),
        ("offline", &thesis[..])
    );
    link.tags_came([document(1), document(2)].into()).unwrap();
    assert_eq!(ana.place().documents.len(), 2);
    link.own_documents_changed([document(1)].into());
    assert_eq!(ana.place().documents, thesis);
    ana.places.write_told();
    let again = Places::open(&ana.folder).unwrap();
    assert_eq!(again.shown().borrow().places[0].documents, thesis);
}

#[tokio::test(start_paused = true)]
async fn what_a_place_tells_is_written_at_most_once_a_second() {
    let (ana, ben, _joined) = places_connected().await;
    ana.places.write_told();
    let places = Arc::clone(&ana.places);
    let writes = tokio::spawn(async move { places.write_what_is_told().await });
    let tells = |number| {
        let documents = [document(number)].into();
        ana.places
            .change(|state| state.known.told(ben.id(), |place| place.documents = documents));
    };
    let on_disk = || {
        Places::open(&ana.folder).unwrap().shown().borrow().places[0]
            .documents
            .clone()
    };
    tells(5);
    tokio::time::sleep(Duration::from_millis(1)).await;
    assert_eq!(on_disk(), [document(5).to_string()]);
    tells(6);
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(on_disk(), [document(5).to_string()]);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(on_disk(), [document(6).to_string()]);
    writes.abort();
}

#[tokio::test]
async fn connect_tries_at_once_and_says_how_it_went() {
    let (ana, ben, joined) = places_connected().await;
    let (id, places) = (ben.id(), &ana.places);
    places.connect_now(id).unwrap();
    assert_eq!(ana.place().state, "online", "it is already");
    drop(joined);
    assert_eq!(at_once(places.wanted_now(id)).await, None);
    assert!(!places.attempt_begins(id), "one of the dialler's own");
    // Pressed in the middle of that: the attempt that ends is not the one asked for.
    places.connect_now(id).unwrap();
    assert_eq!(ana.place().state, "connecting");
    places.attempt_ended(id);
    assert_eq!(ana.place().state, "connecting");
    assert_eq!(at_once(places.wanted_now(id)).await, Some(()));
    assert!(places.attempt_begins(id));
    assert_eq!(
        (ana.place().state, at_once(places.wanted_now(id)).await),
        ("connecting", None)
    );
    places.attempt_ended(id);
    assert_eq!(ana.place().state, "not_reached");
    // Ben's device dials by itself.
    let joined = connected_again(&ben, &ana).await;
    assert_eq!(ana.place().state, "online");
    drop(joined);
    assert_eq!(ana.place().state, "offline", "not as it was before");
}

#[tokio::test]
async fn a_place_without_an_address_connects_by_itself() {
    let (ana, ben) = (Side::new("Ana's laptop", 1), Side::new("Ben's laptop", 2));
    assert_eq!(ana.places.connect_now(ben.id()), Err(PlaceRefusal::NoPlace));
    ana.places.know(ben.id(), None);
    assert_eq!(ana.places.connect_now(ben.id()), Err(PlaceRefusal::NoAddress));
    assert_eq!(ana.place().state, "offline");
}

/// Must not break: E18.14. The key risk of an address: another device answers at it, and gets what is Ben's.
#[tokio::test]
async fn must_not_break_a_different_device_at_a_places_address_is_shown_and_offered_nothing() {
    let (ana, ben, joined) = places_connected().await;
    drop(joined);
    let office = Side::new("Office PC", 2);
    let refused = Joined::new(&ana, &office, ben.as_place());
    assert_eq!(refused.err(), Some(ClosingReason::NoPlace));
    let other = ana.place().other.unwrap();
    assert_eq!(
        (ana.place().state, other.name.as_str(), other.address.as_str()),
        ("other_device", "Office PC", "10.0.0.2")
    );
    // A document sent to Ben's laptop goes nowhere.
    let budget = ana.sends(2, "Budget", &SendTo::Place(ben.id()));
    assert!(Joined::new(&ana, &office, Reached::ForOffer(budget)).is_err());
    assert_eq!(ana.sent(), [("Budget".to_owned(), "other_device")]);
    assert_eq!(office.received(), shows_nothing());
    // Ben's laptop connects from elsewhere: it is online, and the other is still at its address once it goes.
    let joined = connected_again(&ben, &ana).await;
    assert_eq!((ana.place().state, ana.place().other.is_none()), ("online", true));
    drop(joined);
    assert_eq!(ana.place().state, "other_device");
    // Nobody at another address says nothing of this one.
    ana.places.nobody_at(ben.id(), &address("10.0.0.3"));
    assert_eq!(ana.place().state, "other_device");
    ana.places.nobody_at(ben.id(), &address("10.0.0.2"));
    assert_eq!(ana.place().state, "offline");
}

/// Must not break: E18.9. The key risk of a place's id: who knows Ben's id and public key says it is his laptop, and Ana's page
/// shows nothing of it.
#[tokio::test]
async fn must_not_break_who_does_not_prove_the_key_of_a_place_is_a_different_device() {
    let (ana, ben, joined) = places_connected().await;
    drop(joined);
    let ip = [10, 0, 0, 2].into();
    ana.places.key_not_proved(&Reached::ItDialled, ip);
    assert_eq!(
        ana.place().state,
        "offline",
        "whoever connects says nothing of an address"
    );
    ana.places.key_not_proved(&ben.as_place(), ip);
    let other = ana.place().other.unwrap();
    assert_eq!((ana.place().state, other.name.as_str()), ("other_device", "10.0.0.2"));
    let budget = ana.sends(2, "Budget", &SendTo::Place(ben.id()));
    ana.places.key_not_proved(&Reached::ForOffer(budget), ip);
    assert_eq!(ana.sent(), [("Budget".to_owned(), "other_device")]);
    let checked = moved(&ana, &ben, "10.0.0.75", |number| {
        ana.places
            .key_not_proved(&Reached::ToCheck(number), [10, 0, 0, 75].into());
    });
    assert!(checked.await == Ok(AddressChange::OtherDevice("10.0.0.75".into())));
    assert_eq!(ana.place().address.unwrap(), "10.0.0.2");
}

/// An offer to an address is for whoever is there: nobody who can be told apart was.
#[tokio::test]
async fn an_offer_to_an_address_where_no_key_is_proved_is_for_no_other_device() {
    let ana = Side::new("Ana's laptop", 1);
    let offer = ana.sends(1, "Thesis", &SendTo::Address(address("10.0.0.2")));
    ana.places
        .key_not_proved(&Reached::ForOffer(offer), [10, 0, 0, 2].into());
    assert_eq!(ana.sent(), [("Thesis".to_owned(), "connecting")]);
    ana.places.not_reached(offer);
    assert_eq!(ana.sent(), [("Thesis".to_owned(), "not_reached")]);
}

/// An attempt that ends late found another device at an address the place no longer has.
#[tokio::test]
async fn a_different_device_at_an_address_of_before_is_not_said() {
    let (ana, ben, joined) = places_connected().await;
    drop(joined);
    let at_the_old_one = ben.as_place();
    ana.places.change(|state| {
        let new = Some(address("10.0.0.7"));
        state.known.change(ben.id(), |place| place.address = new);
    });
    let office = Side::new("Office PC", 2);
    assert!(Joined::new(&ana, &office, at_the_old_one).is_err());
    assert_eq!(ana.place().state, "offline");
    // This device has the address now that Ben's had.
    let itself = Reached::AsPlace(ben.id(), address("10.0.0.7"));
    assert_eq!(
        Joined::new(&ana, &ana, itself).err(),
        Some(ClosingReason::ReachedItself)
    );
    assert_eq!(ana.place().other.unwrap().name, "Ana's laptop");
}

/// A document is not looked for at the address kept, when the place is connected from elsewhere: another may be there.
#[tokio::test]
async fn a_document_is_dialled_where_the_place_is() {
    let (ana, ben, joined) = places_connected().await;
    let dialled = async || at_once(ana.places.place_with(ben.id(), document(1))).await.flatten();
    assert_eq!(dialled().await, Some(address("10.0.0.2")));
    // Known by its computer's name, at which this device dialled it.
    ana.places.change(|state| {
        state
            .known
            .change(ben.id(), |place| place.address = Some(address("bens-laptop")));
    });
    assert_eq!(dialled().await, Some(address("bens-laptop")));
    drop(joined);
    let link = ana
        .places
        .met(Met {
            device: ben.id(),
            hello: DeviceHello {
                port: 9000,
                ..ben.hello()
            },
            address: ([10, 0, 0, 77], 50_000).into(),
            reached: Reached::ItDialled,
        })
        .unwrap();
    link.tags_came([document(1)].into()).unwrap();
    assert_eq!(dialled().await, Some(address("10.0.0.77:9000")));
    // It connected from the address kept for it, and says no port, as behind a router: the address that is known goes on.
    let at = |typed: &str| Some(address(typed));
    let reached_at = |kept: &str| ana.places.state().links[&ben.id()].reached_at(at(kept).as_ref());
    ana.places.change(|state| {
        let hello = DeviceHello { port: 0, ..ben.hello() };
        state.hello_again(ben.id(), &hello);
    });
    assert_eq!(reached_at("10.0.0.77:9000"), at("10.0.0.77:9000"));
    assert_eq!(reached_at("10.0.0.2"), None, "nowhere that is known");
    // One that has no address dials by itself, for its documents too.
    ana.places
        .change(|state| state.known.change(ben.id(), |place| place.address = None));
    assert_eq!(dialled().await, None);
}

/// What `move_to` answered, once the check of `address` found what `finds` does.
async fn moved(ana: &Side, ben: &Side, typed: &str, finds: impl FnOnce(u64)) -> Result<AddressChange, PlaceRefusal> {
    let places = Arc::clone(&ana.places);
    let (id, to) = (ben.id(), address(typed));
    let moving = tokio::spawn(async move { places.move_to(id, to).await });
    tokio::task::yield_now().await;
    let numbers = ana.places.addresses_to_check();
    assert_eq!(numbers.len(), 1);
    assert_eq!(ana.places.address_to_check(numbers[0]), Some(address(typed)));
    finds(numbers[0]);
    let answer = moving.await.unwrap();
    assert_eq!(ana.places.addresses_to_check(), [0; 0]);
    answer
}

/// Must not break: E18.14. The key risk of changing an address: a mistyped one swaps Ben's laptop for another device.
#[tokio::test]
async fn must_not_break_an_address_is_kept_unless_another_device_answers_there() {
    let (ana, ben, joined) = places_connected().await;
    drop(joined);
    let office = Side::new("Office PC", 75);
    assert!(Joined::new(&ana, &office, ben.as_place()).is_err());
    let is_at = || ana.place().address.unwrap();
    let other = moved(&ana, &ben, "10.0.0.75", |number| {
        assert!(Joined::new(&ana, &office, Reached::ToCheck(number)).is_err());
    });
    assert!(other.await == Ok(AddressChange::OtherDevice("Office PC".into())));
    assert_eq!(is_at(), "10.0.0.2");
    let own = moved(&ana, &ben, "10.0.0.1", |number| {
        assert!(Joined::new(&ana, &ana, Reached::ToCheck(number)).is_err());
    });
    assert!(own.await == Ok(AddressChange::OwnDevice));
    assert_eq!((is_at().as_str(), ana.place().state), ("10.0.0.2", "other_device"));
    let nobody = moved(&ana, &ben, "10.0.0.57", |number| ana.places.nobody_said_who(number));
    assert!(nobody.await == Ok(AddressChange::Kept));
    assert_eq!(
        (is_at().as_str(), ana.place().state),
        ("10.0.0.57", "offline"),
        "the other was at the old one"
    );
    let mut joined = None;
    let itself = moved(&ana, &ben, "10.0.0.2", |number| {
        joined = Some(Joined::new(&ana, &ben, Reached::ToCheck(number)).unwrap());
    });
    assert!(itself.await == Ok(AddressChange::Kept));
    let mut joined = joined.unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!((is_at().as_str(), ana.place().state), ("10.0.0.2", "online"));
    // As it was: nothing to look for.
    assert!(ana.places.move_to(ben.id(), address("10.0.0.2")).await == Ok(AddressChange::Kept));
    let unknown = ana.places.move_to(DeviceId([1; 32]), address("10.0.0.2")).await;
    assert!(unknown == Err(PlaceRefusal::NoPlace));
}

/// Must not break: E18.14. The key risk of looking who answers first: what is found late, or was cancelled, undoes what the person
/// did since.
#[tokio::test]
async fn must_not_break_an_address_given_later_or_cancelled_is_not_overwritten() {
    let (ana, ben, joined) = places_connected().await;
    drop(joined);
    let moves = |typed: &str| {
        let (places, id, to) = (Arc::clone(&ana.places), ben.id(), address(typed));
        tokio::spawn(async move { places.move_to(id, to).await })
    };
    let first = moves("10.0.0.50");
    tokio::task::yield_now().await;
    let late = ana.places.addresses_to_check()[0];
    let second = moves("10.0.0.51");
    assert!(first.await.unwrap() == Ok(AddressChange::Overtaken));
    let number = ana.places.addresses_to_check()[0];
    ana.places.nobody_said_who(number);
    assert!(second.await.unwrap() == Ok(AddressChange::Kept));
    ana.places.nobody_said_who(late);
    assert_eq!(ana.place().address.as_deref(), Some("10.0.0.51"));
    // As it is: that ends the one before too.
    let third = moves("10.0.0.52");
    tokio::task::yield_now().await;
    assert!(moves("10.0.0.51").await.unwrap() == Ok(AddressChange::Kept));
    assert!(third.await.unwrap() == Ok(AddressChange::Overtaken));
    // Cancel.
    let fourth = moves("10.0.0.53");
    tokio::task::yield_now().await;
    let number = ana.places.addresses_to_check()[0];
    fourth.abort();
    let _ = fourth.await;
    ana.places.nobody_said_who(number);
    assert_eq!(ana.place().address.as_deref(), Some("10.0.0.51"));
}

/// Another device was at the old address of Ben's laptop, which Ana met again at a new one.
#[tokio::test]
async fn a_different_device_at_the_old_address_is_forgotten_once_the_place_is_met_elsewhere() {
    let (ana, mut ben, joined) = places_connected().await;
    drop(joined);
    let office = Side::new("Office PC", 2);
    assert!(Joined::new(&ana, &office, ben.as_place()).is_err());
    ben.ip = [10, 0, 0, 57];
    let letter = ben.sends(7, "Letter", &SendTo::Place(ana.id()));
    let mut joined = Joined::new(&ben, &ana, Reached::ForOffer(letter)).unwrap();
    joined.settle([&ben, &ana]).await;
    ana.places.answer(letter, true).unwrap();
    joined.settle([&ben, &ana]).await;
    drop(joined);
    assert_eq!(ana.place().address.as_deref(), Some("10.0.0.57"));
    assert_eq!((ana.place().state, ana.place().other.is_none()), ("offline", true));
}

/// Ben's document arrived, his device was never told so, and Ana removed it: what it offers again is declined, and it sees no
/// sign of her being online.
#[tokio::test]
async fn a_removed_place_that_offers_a_document_again_is_not_told_the_tags() {
    let (mut ana, ben, mut joined) = places_connected().await;
    let letter = ben.sends(7, "Letter", &SendTo::Place(ana.id()));
    joined.settle([&ana, &ben]).await;
    ana.places.answer(letter, true).unwrap();
    joined.settle([&ana, &ben]).await;
    ana.fetches();
    drop(joined);
    ana.places.remove(ben.id()).unwrap();
    let mut again = Joined::new(&ben, &ana, ana.as_place()).unwrap();
    while again.step([&ben, &ana]).await {
        assert_ne!(ben.place().state, "online");
    }
    assert!(!ana.places.is_place(ben.id()));
}

/// The place answers at its new address while a connection it dialled counts: the new one closes, and the address is kept.
#[tokio::test]
async fn an_address_is_kept_also_when_the_connection_that_found_it_does_not_count() {
    let (ana, ben, first) = places_connected().await;
    drop(first);
    let (one, other) = if ana.id() < ben.id() {
        (&ben, &ana)
    } else {
        (&ana, &ben)
    };
    let _counts = connected_again(other, one).await;
    let kept = moved(one, other, "10.0.0.99", |number| {
        let twice = Joined::new(one, other, Reached::ToCheck(number));
        assert_eq!(twice.err(), Some(ClosingReason::Twice));
    });
    assert!(kept.await == Ok(AddressChange::Kept));
    assert_eq!(one.place().address.as_deref(), Some("10.0.0.99"));
}

/// Must not break: E18.14. The key risk of removing a place: it comes back by itself, and changes go on passing.
#[tokio::test]
async fn must_not_break_a_place_removed_stays_removed_whatever_was_going_on() {
    let (ana, ben, mut joined) = places_connected().await;
    // Ana sent two: one accepted, whose document Ben's device has not shown it has, and one not answered. Ben sent her two: one
    // on its way, one she is asked about.
    let accepted = ana.sends(2, "Budget", &SendTo::Place(ben.id()));
    ana.sends(3, "Letter", &SendTo::Place(ben.id()));
    let coming = ben.sends(4, "Minutes", &SendTo::Place(ana.id()));
    ben.sends(5, "Plan", &SendTo::Place(ana.id()));
    joined.settle([&ana, &ben]).await;
    ben.places.answer(accepted, true).unwrap();
    ana.places.answer(coming, true).unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!(ana.places.documents_to_fetch(), [document(4)]);
    let places = Arc::clone(&ana.places);
    let (id, to) = (ben.id(), address("10.0.0.57"));
    let moving = tokio::spawn(async move { places.move_to(id, to).await });
    tokio::task::yield_now().await;
    let number = ana.places.addresses_to_check()[0];
    ana.places.connect_now(ben.id()).unwrap();
    assert_eq!(at_once(ana.places.no_place_any_more(ben.id())).await, None);

    ana.places.remove(ben.id()).unwrap();
    assert_eq!(at_once(ana.places.no_place_any_more(ben.id())).await, Some(()));
    assert!(moving.await.unwrap() == Ok(AddressChange::NoPlace));
    // The check ends late.
    ana.places.nobody_said_who(number);
    assert!(ana.places.documents_to_fetch().is_empty() && ana.places.to_dial().is_empty());
    assert!(ana.received().is_empty() && ana.places.common_with().is_empty());
    joined.settle([&ana, &ben]).await;
    assert!(!joined.is_up(), "its connection ends");
    for _ in 0..3 {
        // Ben's device goes on dialling; each time it is let go.
        let mut again = Joined::new(&ben, &ana, ana.as_place()).unwrap();
        again.settle([&ben, &ana]).await;
        assert!(!again.is_up());
        assert!(!ana.places.is_place(ben.id()) && ana.received().is_empty());
        assert_eq!(ben.place().state, "offline", "not online for a moment either");
    }
    assert_eq!(ana.places.remove(ben.id()), Err(PlaceRefusal::NoPlace));
    let again = Places::open(&ana.folder).unwrap();
    assert!(again.shown().borrow().places.is_empty(), "after a restart");

    // A new document that is accepted makes it a place again, on both sides.
    let diary = ben.sends(6, "Diary", &SendTo::Place(ana.id()));
    let mut joined = Joined::new(&ben, &ana, Reached::ForOffer(diary)).unwrap();
    joined.settle([&ben, &ana]).await;
    assert_eq!(ana.received(), [("Diary".to_owned(), "asked")]);
    ana.places.answer(diary, true).unwrap();
    joined.settle([&ben, &ana]).await;
    assert_eq!((ana.place().state, ben.place().state), ("online", "online"));
}

/// An offer to a place is looked for where the place is known to be now.
#[tokio::test]
async fn an_offer_follows_its_place_to_a_new_address() {
    let (ana, ben, joined) = places_connected().await;
    drop(joined);
    let budget = ana.sends(2, "Budget", &SendTo::Place(ben.id()));
    ana.places.change(|state| {
        let new = Some(address("10.0.0.57"));
        state.known.change(ben.id(), |place| place.address = new);
    });
    assert_eq!(ana.places.dial_for(budget).unwrap().0, address("10.0.0.57"));
}

/// The documents whose document hosts are still to be told that no place is left.
async fn without_place(side: &Side) -> Vec<DocumentId> {
    let documents = at_once(side.places.without_place()).await.unwrap_or_default();
    documents.into_iter().collect()
}

/// Must not break: E18.14. The key risk of removing the last place: claudia is killed right after, and the document waits forever for
/// a place that nobody can remove any more.
#[tokio::test]
async fn must_not_break_the_documents_of_the_last_place_are_kept_until_they_were_told() {
    for connected in [false, true] {
        let (ana, ben, joined) = places_connected().await;
        let joined = connected.then_some(joined);
        assert_eq!(without_place(&ana).await, []);
        // Ben never accepted this one, so that it never had a place.
        ana.sends(2, "Budget", &SendTo::Place(ben.id()));
        ana.places.remove(ben.id()).unwrap();
        assert_eq!(without_place(&ana).await, [document(1)], "{connected}");
        drop(joined);
        let again = Places::open(&ana.folder).unwrap();
        assert!(again.is_without_place(document(1)));
        again.told_without_place(document(1));
        assert!(!again.is_without_place(document(1)));
        assert!(!Places::open(&ana.folder).unwrap().is_without_place(document(1)));
        assert_eq!(without_place(&ben).await, [], "he is told nothing");
    }
}

/// Another place has it, whether connected or not, or accepted it and is about to: nothing changes for the document.
#[tokio::test]
async fn a_document_another_place_has_is_not_without_a_place() {
    let (ana, ben, _joined) = places_connected().await;
    let cleo = Side::new("Cleo's laptop", 3);
    let thesis = ana.sends(1, "Thesis", &cleo.at());
    let mut to_cleo = Joined::new(&ana, &cleo, Reached::ForOffer(thesis)).unwrap();
    to_cleo.settle([&ana, &cleo]).await;
    cleo.places.answer(cleo.asked().unwrap(), true).unwrap();
    while !ana.places.is_place(cleo.id()) {
        assert!(to_cleo.step([&ana, &cleo]).await);
    }
    ana.places.remove(ben.id()).unwrap();
    assert_eq!(without_place(&ana).await, []);
    ana.places.remove(cleo.id()).unwrap();
    assert_eq!(without_place(&ana).await, [document(1)]);
}

/// It was shared again before its document host was told, as when its file was away: it waits for others again.
#[tokio::test]
async fn a_document_shared_again_is_not_without_a_place() {
    let (ana, ben, joined) = places_connected().await;
    ana.places.remove(ben.id()).unwrap();
    drop(joined);
    let thesis = ana.sends(1, "Thesis", &ben.at());
    let mut joined = Joined::new(&ana, &ben, Reached::ForOffer(thesis)).unwrap();
    joined.settle([&ana, &ben]).await;
    if let Some(asked) = ben.asked() {
        ben.places.answer(asked, true).unwrap();
        joined.settle([&ana, &ben]).await;
    }
    assert!(ana.places.is_place(ben.id()));
    assert!(!ana.places.is_without_place(document(1)));
    assert_eq!(without_place(&ana).await, []);
}

/// Ben deleted his copy, so that both have nothing in common any more, and Ana removes his laptop: her document would wait forever, as
/// no place is left that she could remove.
#[tokio::test]
async fn a_document_the_place_had_once_is_without_a_place_too() {
    let (ana, mut ben, mut joined) = places_connected().await;
    ben.has.clear();
    ben.places.change(|state| state.tell(ana.id(), ToSay::Tags));
    joined.settle([&ana, &ben]).await;
    assert_eq!(ana.place().documents, Vec::<String>::new());
    ana.places.write_told();
    let again = Places::open(&ana.folder).unwrap();
    again.remove(ben.id()).unwrap();
    assert!(again.is_without_place(document(1)), "also after a restart");
    // He has it again: it counts once.
    ben.has.insert(document(1));
    ben.places.change(|state| state.tell(ana.id(), ToSay::Tags));
    joined.settle([&ana, &ben]).await;
    assert_eq!(ana.place().documents, [document(1).to_string()]);
    assert!(ana.places.state().known.get(ben.id()).unwrap().had.is_empty());
}

/// A document of Ben's just came, and his laptop did not tell yet that both have it: it counts, but not what another device sent.
#[tokio::test]
async fn a_document_that_just_came_from_the_place_is_without_a_place_too() {
    let (mut ana, ben, mut joined) = places_connected().await;
    let cleo = Side::new("Cleo's laptop", 3);
    ben.sends(2, "Budget", &SendTo::Place(ana.id()));
    joined.settle([&ana, &ben]).await;
    let letter = cleo.sends(3, "Letter", &ana.at());
    let mut to_cleo = Joined::new(&cleo, &ana, Reached::ForOffer(letter)).unwrap();
    to_cleo.settle([&cleo, &ana]).await;
    while let Some(asked) = ana.asked() {
        ana.places.answer(asked, true).unwrap();
    }
    joined.settle([&ana, &ben]).await;
    to_cleo.settle([&cleo, &ana]).await;
    ana.fetches();
    assert_eq!(ana.has.len(), 3);
    ana.places.remove(ben.id()).unwrap();
    let without = without_place(&ana).await;
    assert_eq!(BTreeSet::from_iter(without), BTreeSet::from([document(1), document(2)]));
}
