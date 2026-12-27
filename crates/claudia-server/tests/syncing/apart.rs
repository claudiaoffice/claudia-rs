//! Connected and apart over real connections (Taiga #1063): a window is told that its device is connected once a
//! connection catches up (D3164), and that it is apart once no connection has been caught up for the grace, 1 s, after
//! the document met another device here (the design skeleton's Q1).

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
