//! Windows attaching to and detaching from a document host, and what goes to which.

use super::failing_store::FailingStore;
use super::{NOW, Scratch, lists_a_step, opened, received, shows, steps_of_a_peer};

#[test]
fn an_attached_window_is_told_what_is_there() {
    let scratch = Scratch::new("attached");
    let mut host = opened(&scratch, FailingStore::default());
    let steps = steps_of_a_peer(&["hello"]);
    received(&mut host, &steps[0].clone());
    let attached = host.attach(NOW).unwrap().0;
    assert!(attached.version_vector.contains(steps[0].id));
    assert!(!attached.version_vector.contains(steps[1].id));
}

#[test]
fn what_is_delivered_goes_to_every_window_attached() {
    let scratch = Scratch::new("fan-out");
    let mut host = opened(&scratch, FailingStore::default());
    let ana = host.attach(NOW).unwrap().0.window;
    let ben = host.attach(NOW).unwrap().0.window;
    let step = steps_of_a_peer(&[]).remove(0);
    let events = received(&mut host, &step.clone());
    let windows: Vec<_> = events.iter().map(|(window, _)| *window).collect();
    assert_eq!(windows, [ana, ben, ana, ben]);
    assert!(
        events[..2].iter().all(|(_, event)| shows(Some(event), "c")),
        "{events:?}"
    );
    assert!(
        events[2..].iter().all(|(_, event)| lists_a_step(Some(event))),
        "{events:?}"
    );
}

#[test]
fn a_detached_window_is_sent_nothing_more() {
    let scratch = Scratch::new("detached");
    let mut host = opened(&scratch, FailingStore::default());
    let ana = host.attach(NOW).unwrap().0.window;
    let ben = host.attach(NOW).unwrap().0.window;
    assert_ne!(ana, ben);
    host.detach(ana, NOW);
    let steps = steps_of_a_peer(&["hello"]);
    let events = received(&mut host, &steps[0].clone());
    assert!(
        matches!(
            events.as_slice(),
            [(window, event), (to, line)]
                if (*window, *to) == (ben, ben) && shows(Some(event), "c") && lists_a_step(Some(line))
        ),
        "{events:?}"
    );
    host.detach(ben, NOW);
    host.detach(ben, NOW);
    assert_eq!(received(&mut host, &steps[1].clone()), []);
}
