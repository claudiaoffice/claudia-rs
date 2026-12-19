//! Windows attaching to and detaching from a document host, and what goes to which.

use claudia_server::host::WindowEvent;

use super::failing_store::FailingStore;
use super::{NOW, Scratch, opened, received, steps_of_a_peer};

#[test]
fn an_attached_window_is_told_what_is_there() {
    let scratch = Scratch::new("attached");
    let mut host = opened(&scratch, FailingStore::default());
    let steps = steps_of_a_peer(&["hello"]);
    received(&mut host, &steps[0].clone());
    let attached = host.attach();
    assert!(attached.version_vector.contains(steps[0].id));
    assert!(!attached.version_vector.contains(steps[1].id));
}

#[test]
fn what_is_delivered_goes_to_every_window_attached() {
    let scratch = Scratch::new("fan-out");
    let mut host = opened(&scratch, FailingStore::default());
    let ana = host.attach().window;
    let ben = host.attach().window;
    let step = steps_of_a_peer(&[]).remove(0);
    let events = received(&mut host, &step.clone());
    let delivered = WindowEvent::StepsDeliveredInterim { steps: vec![step.id] };
    assert_eq!(events, [(ana, delivered.clone()), (ben, delivered)]);
}

#[test]
fn a_detached_window_is_sent_nothing_more() {
    let scratch = Scratch::new("detached");
    let mut host = opened(&scratch, FailingStore::default());
    let ana = host.attach().window;
    let ben = host.attach().window;
    assert_ne!(ana, ben);
    host.detach(ana, NOW);
    let steps = steps_of_a_peer(&["hello"]);
    let events = received(&mut host, &steps[0].clone());
    assert_eq!(
        events,
        [(
            ben,
            WindowEvent::StepsDeliveredInterim {
                steps: vec![steps[0].id]
            }
        )]
    );
    host.detach(ben, NOW);
    host.detach(ben, NOW);
    assert_eq!(received(&mut host, &steps[1].clone()), []);
}
