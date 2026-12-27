//! What removing a place does to the documents (D3215): they stay on both devices, and changes no longer pass between the two.

use std::time::Duration;

use claudia_server::program::DocumentId;

use crate::devices::{Author, Device, creating_step};
use crate::steps::agree;

/// The document both have, as the pages name it.
fn on_both(device: &Device) -> Vec<String> {
    device.places().shown().borrow().places[0].documents.clone()
}

/// Must not break: E18.14. The key risk of removing a place: what Ben writes still reaches Ana, who thinks it does not; or her
/// document goes with the place.
#[tokio::test]
async fn must_not_break_a_removed_place_gets_and_sends_no_more_steps_and_both_keep_the_document() {
    let mut ben = Author::new(20);
    let a = Device::start("a", &[], &[]).await;
    let b = Device::start("b", &[], &[a.address()]).await;
    let before = ben.types("b", 1);
    b.types(&before).await;
    agree(&[&a, &b], &before).await;
    let document = DocumentId::of_creating_step(creating_step().id).to_string();
    assert_eq!((on_both(&a), on_both(&b)), (vec![document.clone()], vec![document]));

    a.places().remove(b.places().this_device().id).unwrap();
    // The connection for the document ends too, and none is made again: the diallers wait a second at most.
    let mut counts = b.counts();
    let ended = counts.wait_for(|counts| counts.kept == 0);
    tokio::time::timeout(Duration::from_secs(10), ended)
        .await
        .unwrap()
        .unwrap();
    let after = ben.types("b", 1);
    b.types(&after).await;
    let anas = a.main().await;
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert_eq!(a.main().await, anas);
    assert_ne!(b.main().await, anas);
    assert_eq!(a.counts().borrow().kept, 0);
    assert!(a.places().shown().borrow().places.is_empty());
}
