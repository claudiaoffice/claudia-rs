//! Two connections between the same two programs for one document: the one not kept closes "twice" (D3161).

use super::*;

/// D3161: of two connections each end dialled, the one the smaller program run dialled is kept; this end's id is
/// random, and none is above `[0xff; 8]` but that one.
#[tokio::test]
async fn a_connection_that_loses_to_one_kept_closes_twice() {
    let scratch = Scratch::new("twice-loses");
    let kept = KeptConnections::new();
    let _dialled_here = kept.keep(letter(), [0; 8], [0xff; 8], true).unwrap();
    let (mut other, ended) = listening_kept(std::sync::Arc::new(scratch.documents(&[])), kept);
    other.hellos_as([0xff; 8], vec![STEP_FORMAT]).await;
    assert_eq!(other.message().await, Message::Closing(ClosingReason::Twice));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Twice));
}

/// D3161: of two connections the same end dialled, the newer is kept, and the older closes "twice".
#[tokio::test]
async fn a_connection_replaced_by_a_newer_one_closes_twice() {
    let scratch = Scratch::new("twice-replaced");
    let kept = KeptConnections::new();
    let documents = std::sync::Arc::new(scratch.documents(&[]));
    let (mut other, ended) = listening_kept(documents, std::sync::Arc::clone(&kept));
    other.met().await;
    let _newer = kept.keep(letter(), [0; 8], [9; 8], false).unwrap();
    assert_eq!(other.message().await, Message::Closing(ClosingReason::Twice));
    assert_eq!(ended.await.unwrap(), Ended::Closed(ClosingReason::Twice));
}
