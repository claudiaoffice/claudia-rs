//! Connected and apart over real connections (Taiga #1063): a window is told that its device is connected once a
//! connection catches up (D3164), and that it is apart once no connection has been caught up for the grace, 1 s, after
//! the document met another device here (the design skeleton's Q1); and that it waits for nobody once the last place that has the
//! document is removed (D3218).

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::time::{Duration, Instant};

use claudia_server::host::{AttachedWindow, WindowEvent};

use crate::devices::Device;

/// Waits for `window`'s next `connected` event, its other events passed over.
async fn next_connected(window: &mut AttachedWindow) -> (bool, bool) {
    let waiting = async {
        loop {
            if let Some(WindowEvent::Connected { connected, apart }) = window.next_event().await {
                return (connected, apart);
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(10), waiting).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_device_whose_connection_goes_is_apart_after_the_grace_and_connected_when_it_is_back() {
    let a = Device::start("a", &[], &[]).await;
    let mut b = Device::start("b", &[], &[a.address()]).await;
    let mut window = b.window().await;
    if !window.welcome().connected {
        assert_eq!(next_connected(&mut window).await, (true, false));
    }
    b.disconnect();
    let gone = Instant::now();
    assert_eq!(
        next_connected(&mut window).await,
        (false, false),
        "not connected, not apart yet"
    );
    assert!(
        gone.elapsed() < Duration::from_millis(900),
        "at once: {:?}",
        gone.elapsed()
    );
    assert_eq!(
        next_connected(&mut window).await,
        (false, true),
        "apart after the grace"
    );
    assert!(gone.elapsed() >= Duration::from_millis(900), "{:?}", gone.elapsed());
    b.connect(&[a.address()]).await;
    assert_eq!(next_connected(&mut window).await, (true, false), "connected again");
}

/// Whether `window` is told nothing of being connected or apart for longer than the grace.
async fn is_told_nothing_more(window: &mut AttachedWindow) -> bool {
    let next = tokio::time::timeout(Duration::from_millis(1_500), async {
        loop {
            if let Some(WindowEvent::Connected { .. }) = window.next_event().await {
                return;
            }
        }
    });
    next.await.is_err()
}

/// Ben's device goes for good, or is there as Ana removes it: either way her window doesn't wait for it any more, nor after claudia
/// started again.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_a_device_whose_last_place_is_removed_waits_for_nobody() {
    for connected in [true, false] {
        let b = Device::start(&format!("b-{connected}"), &[], &[]).await;
        let a = Device::start(&format!("a-{connected}"), &[], &[b.address()]).await;
        let mut window = a.window().await;
        if !window.welcome().connected {
            assert_eq!(next_connected(&mut window).await, (true, false));
        }
        let ben = b.places().this_device().id;
        let mut b = Some(b);
        if !connected {
            b.take().unwrap().stop().await;
            assert_eq!(next_connected(&mut window).await, (false, false));
            assert_eq!(next_connected(&mut window).await, (false, true));
        }
        a.places().remove(ben).unwrap();
        while next_connected(&mut window).await != (false, false) {}
        assert!(is_told_nothing_more(&mut window).await, "{connected}");
        drop(window);
        let a = Device::start_again(a.stopped().await, &[]).await;
        let mut window = a.window().await;
        assert!(!window.welcome().connected && !window.welcome().apart);
        assert!(is_told_nothing_more(&mut window).await, "{connected}, started again");
        a.stop().await;
    }
}

/// Cleo's device has the document too, and is away: Ana's goes on waiting as Ben's is removed.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn a_device_waits_on_while_another_place_has_the_document() {
    let (b, c) = (Device::start("b", &[], &[]).await, Device::start("c", &[], &[]).await);
    let a = Device::start("a", &[], &[b.address(), c.address()]).await;
    let mut shown = a.places().shown();
    let both_have = shown.wait_for(|shown| {
        let with_it = shown.places.iter().filter(|place| !place.documents.is_empty());
        with_it.count() == 2
    });
    tokio::time::timeout(Duration::from_secs(10), both_have)
        .await
        .unwrap()
        .unwrap();
    let mut window = a.window().await;
    if !window.welcome().connected {
        assert_eq!(next_connected(&mut window).await, (true, false));
    }
    let (ben, cleo) = (b.places().this_device().id, c.places().this_device().id);
    c.stop().await;
    a.places().remove(ben).unwrap();
    while next_connected(&mut window).await != (false, true) {}
    a.places().remove(cleo).unwrap();
    assert_eq!(next_connected(&mut window).await, (false, false));
    assert!(is_told_nothing_more(&mut window).await);
}
