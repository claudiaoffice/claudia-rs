//! Two connections at once, places that know each other, and everything in random order.

use super::*;

/// Ana's and Ben's devices, places of each other, connected by the one Ana dialled.
pub(super) async fn places_connected() -> (Side, Side, Joined) {
    let (ana, mut ben, offer, mut joined) = thesis_sent().await;
    ben.places.answer(offer, true).unwrap();
    joined.settle([&ana, &ben]).await;
    ben.fetches();
    ben.places.change(|state| state.tell(ana.id(), ToSay::Tags));
    joined.settle([&ana, &ben]).await;
    ana.places.dismiss(offer).unwrap();
    ben.places.dismiss(offer).unwrap();
    (ana, ben, joined)
}

#[tokio::test]
async fn a_place_is_asked_too_and_can_have_several_questions_open() {
    let (ana, ben, mut joined) = places_connected().await;
    let to = SendTo::Place(ben.id());
    let budget = ana.sends(2, "Budget", &to);
    let diary = ana.sends(3, "Diary", &to);
    joined.settle([&ana, &ben]).await;
    let asked = |name: &str| (name.to_owned(), "asked");
    assert_eq!(ben.received(), [asked("Budget"), asked("Diary")]);
    assert!(
        ben.places
            .shown()
            .borrow()
            .received
            .iter()
            .all(|received| received.from_a_place)
    );
    ben.places.answer(diary, false).unwrap();
    joined.settle([&ana, &ben]).await;
    assert!(joined.is_up(), "a place stays connected");
    assert_eq!(ben.received(), [asked("Budget")]);
    ana.places.take_back(budget).unwrap();
}

#[tokio::test]
async fn a_second_document_to_a_stranger_waits_for_the_answer_to_the_first() {
    let (ana, ben, thesis, mut joined) = thesis_sent().await;
    let budget = ana.sends(2, "Budget", &ben.at());
    // Its address is looked for too, though the device turns out to be the same.
    let mut second = Joined::new(&ana, &ben, Reached::ForOffer(budget)).unwrap();
    joined.settle([&ana, &ben]).await;
    second.settle([&ana, &ben]).await;
    assert!(!joined.is_up() && second.is_up(), "the newer one counts");
    assert_eq!(ben.received(), shows("asked"));
    ben.places.answer(thesis, false).unwrap();
    second.settle([&ana, &ben]).await;
    assert_eq!(ben.received(), [("Budget".to_owned(), "asked")]);
}

#[tokio::test]
async fn both_dial_and_the_offer_goes_over_the_connection_that_counts() {
    let (ana, ben, first) = places_connected().await;
    let budget = ana.sends(2, "Budget", &ben.at());
    drop(first);
    let (smaller, larger) = if ana.id() < ben.id() {
        (&ana, &ben)
    } else {
        (&ben, &ana)
    };
    let mut counts = Joined::new(smaller, larger, larger.as_place()).unwrap();
    let refused = Joined::new(larger, smaller, smaller.as_place());
    assert_eq!(refused.err(), Some(ClosingReason::Twice));
    counts.settle([smaller, larger]).await;
    assert!(counts.is_up(), "both ends keep the same one");
    // Its device was not known to be Ben's until his address answered.
    let looked_for = Joined::new(&ana, &ben, Reached::ForOffer(budget));
    let sides = [smaller, larger];
    counts.settle(sides).await;
    if let Ok(mut newer) = looked_for {
        newer.settle([&ana, &ben]).await;
    }
    assert_eq!(ben.received(), [("Budget".to_owned(), "asked")]);
}

#[tokio::test]
async fn places_know_what_both_have_and_nothing_else() {
    let (mut ana, ben, mut joined) = places_connected().await;
    ana.has.insert(document(3));
    ana.places.change(|state| state.tell(ben.id(), ToSay::Tags));
    joined.settle([&ana, &ben]).await;
    assert_eq!(ben.places.common_with(), [(ana.id(), BTreeSet::from([document(1)]))]);
    let address = tokio::time::timeout(Duration::ZERO, ben.places.place_with(ana.id(), document(1))).await;
    assert_eq!(address.unwrap().unwrap().shown(), "10.0.0.1");
    let diary = tokio::time::timeout(Duration::ZERO, ben.places.place_with(ana.id(), document(3))).await;
    assert!(diary.is_err(), "waits until both have it");
}

#[derive(Debug, Clone, Copy)]
enum Happens {
    /// One thing is said or arrives.
    Goes,
    /// Ana's device dials, or Ben's, if he knows her.
    AnaDials,
    BenDials,
    /// The oldest connection breaks, or the newest.
    OldestBreaks,
    NewestBreaks,
    Accepts,
    Declines,
    TakesBack,
    /// Everybody was away for longer than a short break.
    LongBreak,
}

fn anything() -> impl Strategy<Value = Happens> {
    prop_oneof![
        12 => Just(Happens::Goes),
        3 => Just(Happens::AnaDials),
        3 => Just(Happens::BenDials),
        1 => Just(Happens::OldestBreaks),
        1 => Just(Happens::NewestBreaks),
        2 => Just(Happens::Accepts),
        1 => Just(Happens::Declines),
        1 => Just(Happens::TakesBack),
        1 => Just(Happens::LongBreak),
    ]
}

fn dial(joined: &mut Vec<Joined>, dialler: &Side, other: &Side) {
    let offer = dialler.places.offers_to_dial().first().copied();
    let reached = match offer {
        Some(offer) => Reached::ForOffer(offer),
        None if dialler.places.is_place(other.id()) => other.as_place(),
        None => return,
    };
    if let Ok(new) = Joined::new(dialler, other, reached) {
        // Kept with Ana's end first, so that every connection is carried alike.
        let [ours, its] = new.ends;
        let ends = if dialler.ip[3] == 1 { [ours, its] } else { [its, ours] };
        joined.push(Joined { ends });
    }
}

/// Lets one thing happen: `offer` is Ana's, the first of `sides`.
async fn happen(happens: Happens, offer: OfferId, joined: &mut Vec<Joined>, [ana, ben]: [&Side; 2]) {
    match happens {
        Happens::Goes => {
            for each in joined.iter_mut() {
                each.step([ana, ben]).await;
            }
        }
        Happens::AnaDials => dial(joined, ana, ben),
        Happens::BenDials => dial(joined, ben, ana),
        Happens::OldestBreaks => {
            (!joined.is_empty()).then(|| joined.remove(0));
        }
        Happens::NewestBreaks => {
            joined.pop();
        }
        Happens::Accepts => {
            ben.asked().map(|asked| ben.places.answer(asked, true));
        }
        Happens::Declines => {
            ben.asked().map(|asked| ben.places.answer(asked, false));
        }
        Happens::TakesBack => {
            let _ = ana.places.take_back(offer);
        }
        Happens::LongBreak => {
            joined.clear();
            tokio::time::sleep(SHORT_BREAK).await;
            for side in [ana, ben] {
                side.places.change(State::give_up);
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    /// Must not break: E18.14. The key risk of offers over connections that break and cross: one is a place of the other
    /// and not the other way round, or a question or an answer stays behind for good.
    #[test]
    fn must_not_break_whatever_happens_both_agree_once_they_are_connected(happened in proptest::collection::vec(anything(), 0..60)) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().start_paused(true).build().unwrap();
        runtime.block_on(async {
            let (mut ana, mut ben) = (Side::new("Ana's laptop", 1), Side::new("Ben's laptop", 2));
            ana.has.insert(document(1));
            let offer = ana.sends(1, "Thesis", &ben.at());
            let mut joined: Vec<Joined> = Vec::new();
            for happens in happened {
                happen(happens, offer, &mut joined, [&ana, &ben]).await;
                ben.fetches();
            }
            // Then the network is there for good, and Ben answers whatever he is asked.
            joined.clear();
            for _ in 0..4 {
                dial(&mut joined, &ana, &ben);
                dial(&mut joined, &ben, &ana);
                for _ in 0..200 {
                    for each in &mut joined {
                        each.step([&ana, &ben]).await;
                    }
                }
                ben.asked().map(|asked| ben.places.answer(asked, true));
                for _ in 0..200 {
                    for each in &mut joined {
                        each.step([&ana, &ben]).await;
                    }
                }
                ben.fetches();
                joined.retain(Joined::is_up);
            }
            // Whoever is still away by then is given up.
            joined.retain(|joined| ana.places.is_place(ben.id()) && joined.is_up());
            tokio::time::sleep(SHORT_BREAK).await;
            for side in [&ana, &ben] {
                side.places.change(State::give_up);
            }
            let agree = ana.places.is_place(ben.id()) == ben.places.is_place(ana.id());
            prop_assert!(agree, "Ana shows {:?}, Ben {:?}", ana.sent(), ben.received());
            prop_assert!(ben.received().iter().all(|(_, state)| matches!(*state, "arrived" | "withdrawn")), "{:?}", ben.received());
            let accepted = ana.sent() == shows("accepted");
            prop_assert_eq!(accepted, ana.places.is_place(ben.id()));
            prop_assert_eq!(accepted, ben.received() == shows("arrived"));
            Ok(())
        })?;
    }

    /// Must not break: E18.14. The key risk of removing a place: something that was on its way makes it one again.
    #[test]
    fn must_not_break_whatever_happened_before_a_place_removed_stays_removed(
        happened in proptest::collection::vec(anything(), 0..40),
        after in proptest::collection::vec(anything(), 0..40),
    ) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().start_paused(true).build().unwrap();
        runtime.block_on(async {
            let (mut ana, mut ben) = (Side::new("Ana's laptop", 1), Side::new("Ben's laptop", 2));
            ana.has.insert(document(1));
            let offer = ana.sends(1, "Thesis", &ben.at());
            let mut joined: Vec<Joined> = Vec::new();
            for happens in happened {
                happen(happens, offer, &mut joined, [&ana, &ben]).await;
                ben.fetches();
            }
            if ana.places.remove(ben.id()).is_err() {
                return Ok(());
            }
            for happens in after {
                happen(happens, offer, &mut joined, [&ana, &ben]).await;
                ben.fetches();
                prop_assert!(!ana.places.is_place(ben.id()));
                prop_assert!(ana.places.to_dial().is_empty() && ana.places.offers_to_dial().is_empty());
            }
            Ok(())
        })?;
    }
}

#[tokio::test]
async fn the_connection_of_the_smaller_device_takes_the_place_of_the_others() {
    let (ana, ben, first) = places_connected().await;
    drop(first);
    let (smaller, larger) = if ana.id() < ben.id() {
        (&ana, &ben)
    } else {
        (&ben, &ana)
    };
    let mut there = Joined::new(larger, smaller, smaller.as_place()).unwrap();
    there.settle([larger, smaller]).await;
    let mut counts = Joined::new(smaller, larger, larger.as_place()).unwrap();
    counts.settle([smaller, larger]).await;
    there.settle([larger, smaller]).await;
    assert!(counts.is_up() && !there.is_up());
}

/// A place is called as it calls itself, also where a document was sent to it before.
#[tokio::test]
async fn a_place_that_was_renamed_is_shown_with_its_new_name() {
    let (ana, ben, joined) = places_connected().await;
    drop(joined);
    ana.sends(2, "Budget", &SendTo::Place(ben.id()));
    let reached = Reached::ItDialled;
    let hello = DeviceHello {
        name: "Ben's desktop".into(),
        ..ben.hello()
    };
    let address = SocketAddr::from((ben.ip, 50_000));
    let _link = ana
        .places
        .met(Met {
            device: ben.id(),
            hello,
            address,
            reached,
        })
        .unwrap();
    let shown = ana.places.shown().borrow().clone();
    assert_eq!(shown.places[0].name, "Ben's desktop");
    assert_eq!(shown.sent[0].to, "Ben's desktop");
}

/// Ben sent Ana two documents, of which a stranger is asked about one; as he accepts hers, she is a place, and is asked about
/// both.
#[tokio::test]
async fn one_who_becomes_a_place_is_asked_about_every_document_that_waited() {
    let (ana, ben, thesis, mut joined) = thesis_sent().await;
    for (number, name) in [(5, "Letter"), (6, "Minutes")] {
        ben.places.send(document(number), &file(name), &ana.at()).unwrap();
        let offer = ben.places.state().offers.sent.last().unwrap().offer;
        joined = Joined::new(&ben, &ana, Reached::ForOffer(offer)).unwrap_or(joined);
        joined.settle([&ben, &ana]).await;
    }
    assert_eq!(ana.received(), [("Letter".to_owned(), "asked")]);
    ben.places.answer(thesis, true).unwrap();
    joined.settle([&ben, &ana]).await;
    assert_eq!(ana.received().len(), 2);
}

/// Two documents were accepted, and Ben's device shows it has the one and then the other: neither is offered again.
#[tokio::test]
async fn each_document_accepted_is_settled_once_the_other_device_has_it() {
    let (ana, ben, joined) = places_connected().await;
    drop(joined);
    let sent = [(2, "Budget"), (3, "Letter")].map(|(number, name)| ana.sends(number, name, &SendTo::Place(ben.id())));
    let link = ana
        .places
        .met(Met {
            device: ben.id(),
            hello: ben.hello(),
            address: (ben.ip, 50_000).into(),
            reached: Reached::ItDialled,
        })
        .unwrap();
    for offer in sent {
        let accepted = crate::connection::wire::OfferAnswer { offer, accepted: true };
        link.came(Message::OfferAnswer(accepted)).unwrap();
    }
    let settled = || {
        let state = ana.places.state();
        sent.map(|offer| state.offers.sent.iter().any(|sent| sent.offer == offer && sent.settled))
    };
    // This device's own documents changing says nothing of the other's.
    link.own_documents_changed([document(2)].into());
    assert_eq!(ana.places.common_with(), [(ben.id(), [document(2)].into())]);
    assert_eq!(settled(), [false, false]);
    link.tags_came([document(2)].into()).unwrap();
    assert_eq!(settled(), [true, false]);
    link.tags_came([document(2), document(3)].into()).unwrap();
    assert_eq!(settled(), [true, true]);
}

/// Of an answer that comes too late, the other device is told that the offer no longer stands; but not when it was accepted
/// and is over.
#[tokio::test]
async fn a_late_answer_is_told_that_the_offer_does_not_stand() {
    let (ana, ben, joined) = places_connected().await;
    drop(joined);
    let mut link = ana
        .places
        .met(Met {
            device: ben.id(),
            hello: ben.hello(),
            address: (ben.ip, 50_000).into(),
            reached: Reached::ItDialled,
        })
        .unwrap();
    let thesis = ana.places.state().offers.sent[0].offer;
    let answers = |link: &PlaceLink, offer| {
        let answer = crate::connection::wire::OfferAnswer { offer, accepted: true };
        link.came(Message::OfferAnswer(answer)).unwrap();
    };
    answers(&link, thesis);
    let unknown = OfferId([9; 16]);
    answers(&link, unknown);
    let mut said = Vec::new();
    while let Ok(to_say) = tokio::time::timeout(Duration::ZERO, link.next()).await {
        if let ToSay::Message(message) = to_say {
            said.push(message);
        }
    }
    assert_eq!(said, [Message::OfferWithdrawn(unknown)]);
}

/// Must not break: E18.14. The key risk of making offers again: Ben is asked about a document he has, each time his claudia
/// starts.
#[tokio::test]
async fn must_not_break_a_document_that_ben_has_is_not_offered_again() {
    let (ana, ben, offer, mut joined) = thesis_sent().await;
    ben.places.answer(offer, true).unwrap();
    // His device says what it has before it begins to fetch, and once more when it did.
    joined.settle([&ana, &ben]).await;
    let mut ben = ben;
    ben.fetches();
    ben.places.change(|state| state.tell(ana.id(), ToSay::Tags));
    joined.settle([&ana, &ben]).await;
    drop(joined);
    // Started again, it knows of no offer.
    ben.places.change(|state| state.offers = Offers::default());
    let mut joined = Joined::new(&ana, &ben, ben.as_place()).unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!(ben.received(), shows_nothing());
}

/// A place whose other document was accepted stays one, whatever becomes of the offer that made it a place.
#[tokio::test]
async fn a_late_decline_forgets_no_place_that_accepted_another_document() {
    let (ana, ben, thesis, mut joined) = thesis_sent().await;
    ben.places.answer(thesis, true).unwrap();
    joined.settle([&ana, &ben]).await;
    let budget = ana.sends(2, "Budget", &SendTo::Place(ben.id()));
    let pressed_twice = ana.sends(2, "Budget", &SendTo::Place(ben.id()));
    assert_eq!(pressed_twice, budget);
    joined.settle([&ana, &ben]).await;
    ben.places.answer(budget, true).unwrap();
    joined.settle([&ana, &ben]).await;
    // As if "Thesis" had never been named to Ben's device, and he was asked again.
    let declined = |offer| {
        let answer = crate::connection::wire::OfferAnswer { offer, accepted: false };
        joined.ends[0]
            .link
            .as_ref()
            .unwrap()
            .came(Message::OfferAnswer(answer))
            .unwrap();
    };
    declined(thesis);
    assert!(ana.places.is_place(ben.id()));
    declined(budget);
    assert!(!ana.places.is_place(ben.id()));
}

/// An honest device never asks more than a place takes.
#[tokio::test]
async fn a_place_is_made_sixteen_offers_at_once_and_the_next_once_one_is_answered() {
    let (ana, ben, mut joined) = places_connected().await;
    for number in 10..30 {
        ana.sends(number, &format!("Document {number}"), &SendTo::Place(ben.id()));
    }
    joined.settle([&ana, &ben]).await;
    assert!(joined.is_up());
    assert_eq!(ben.received().len(), 16);
    ben.places.answer(ben.asked().unwrap(), false).unwrap();
    joined.settle([&ana, &ben]).await;
    assert_eq!(ben.received().len(), 16);
    assert!(ben.received().contains(&("Document 26".to_owned(), "asked")));
}

/// One that is not honest is refused the seventeenth.
#[tokio::test]
async fn a_place_that_asks_about_more_than_sixteen_is_refused() {
    let (ana, ben, joined) = places_connected().await;
    drop(joined);
    let link = ben
        .places
        .met(Met {
            device: ana.id(),
            hello: ana.hello(),
            address: (ana.ip, 50_000).into(),
            reached: Reached::ItDialled,
        })
        .unwrap();
    for number in 1..=16 {
        assert_eq!(link.came(strangers::offer(number)), Ok(()), "{number}");
    }
    assert_eq!(link.came(strangers::offer(17)), Err(ClosingReason::Limit));
}

/// Of the offers that ended, only so many are remembered, the newest; one still open is never forgotten.
#[tokio::test]
async fn only_offers_that_ended_long_ago_are_forgotten() {
    let (ana, ben) = (Side::new("Ana's laptop", 1), Side::new("Ben's laptop", 2));
    let kept = u8::try_from(offers::ENDED_KEPT).unwrap();
    let nowhere = |number: u8| SendTo::Address(DeviceAddress::typed(&format!("10.0.1.{number}")).unwrap());
    let open = ana.sends(500, "Thesis", &ben.at());
    let ended: Vec<OfferId> = (0..kept + 2)
        .map(|number| {
            let offer = ana.sends(u64::from(number), "Letter", &nowhere(number));
            ana.places.not_reached(offer);
            offer
        })
        .collect();
    let remembered: Vec<OfferId> = ana.places.state().offers.sent.iter().map(|sent| sent.offer).collect();
    assert_eq!(remembered.len(), offers::ENDED_KEPT);
    assert_eq!((remembered[0], &remembered[1..]), (open, &ended[3..]));

    let link = strangers::stranger(&ben, 1, [10, 0, 0, 9]);
    link.came(strangers::offer(200)).unwrap();
    ben.places.answer(OfferId([200; 16]), true).unwrap();
    let coming = OfferedDocument {
        offer: OfferId([200; 16]),
        document: document(1).creating_step(),
        access_key: document(1).access_key(),
    };
    link.came(Message::OfferedDocument(coming)).unwrap();
    link.came(strangers::offer(201)).unwrap();
    for number in 0..kept + 2 {
        link.came(strangers::offer(number)).unwrap();
        ben.places.answer(OfferId([number; 16]), false).unwrap();
    }
    let state = ben.places.state();
    let remembered: Vec<u8> = state
        .offers
        .received
        .iter()
        .map(|received| received.offer.0[0])
        .collect();
    assert_eq!(remembered.len(), offers::ENDED_KEPT);
    assert_eq!(
        remembered[..3],
        [200, 201, 4],
        "what comes, what is asked, and the newest that ended"
    );
}

/// Two devices go away one after the other: what each was asked is given up ten seconds after it went, not both at once.
#[tokio::test(start_paused = true)]
async fn each_device_has_its_own_ten_seconds() {
    let ben = Side::new("Ben's laptop", 2);
    let places = Arc::clone(&ben.places);
    let clock = tokio::spawn(async move { places.give_up_after_a_break().await });
    let links = [1, 2].map(|number| {
        let link = strangers::stranger(&ben, number, [10, 0, 0, number + 10]);
        link.came(strangers::offer(number)).unwrap();
        link
    });
    for link in links {
        drop(link);
        tokio::time::sleep(Duration::from_secs(6)).await;
    }
    let state = |number: u8, state| (format!("Offer {number}"), state);
    assert_eq!(ben.received(), [state(1, "withdrawn"), state(2, "asked")]);
    tokio::time::sleep(Duration::from_millis(4_010)).await;
    assert_eq!(ben.received(), [state(1, "withdrawn"), state(2, "withdrawn")]);
    clock.abort();
}

/// A connection another took the place of says nothing more, whatever still comes on it.
#[tokio::test]
async fn what_comes_on_a_connection_that_no_longer_counts_changes_nothing() {
    let ben = Side::new("Ben's laptop", 2);
    let before = strangers::stranger(&ben, 1, [10, 0, 0, 9]);
    before.came(strangers::offer(1)).unwrap();
    let now = strangers::stranger(&ben, 1, [10, 0, 0, 9]);
    assert_eq!(before.came(strangers::offer(2)), Err(ClosingReason::Twice));
    before.own_documents_changed([document(1)].into());
    assert!(ben.places.state().links.values().all(|link| link.common.is_empty()));
    drop(before);
    assert_eq!(ben.received(), [("Offer 1".to_owned(), "asked")]);
    assert_eq!(now.came(strangers::offer(1)), Ok(()));
}

/// Ana takes it back while Ben's device is looked for: once it answers, it is offered nothing.
#[tokio::test]
async fn an_offer_taken_back_while_its_device_is_looked_for_is_not_made() {
    let (ana, ben) = (Side::new("Ana's laptop", 1), Side::new("Ben's laptop", 2));
    let offer = ana.sends(1, "Thesis", &ben.at());
    ana.places.take_back(offer).unwrap();
    let reached = Joined::new(&ana, &ben, Reached::ForOffer(offer));
    assert_eq!(reached.err(), Some(ClosingReason::NoPlace));
    ana.places.other_is_busy(offer);
    assert_eq!(ana.sent(), shows_nothing());
    assert_eq!(ben.received(), shows_nothing());
    assert_eq!(
        ana.places.place_with(ben.id(), document(1)).await,
        None,
        "it is no place"
    );
}

/// The disk takes no more: the two are places of each other until claudia stops.
#[tokio::test]
async fn a_place_that_cannot_be_written_is_one_all_the_same() {
    let (ana, ben, offer, mut joined) = thesis_sent().await;
    // Nothing can be written where a folder is.
    std::fs::create_dir(ben.folder.join("places.toml")).unwrap();
    ben.places.answer(offer, true).unwrap();
    joined.settle([&ana, &ben]).await;
    assert!(ben.places.is_place(ana.id()));
}

#[test]
fn a_file_is_shown_with_its_app_or_none_that_is_not_known() {
    let shown = |app| shown::FileShown::from(&OfferedFile { app, ..file("Thesis") }).app;
    assert_eq!(shown(OfferedApp::Composes), Some("composes"));
    assert_eq!(shown(OfferedApp::Computes), Some("computes"));
    assert_eq!(shown(OfferedApp::Creates), Some("creates"));
    assert_eq!(shown(OfferedApp::Unknown(9)), None);
}
