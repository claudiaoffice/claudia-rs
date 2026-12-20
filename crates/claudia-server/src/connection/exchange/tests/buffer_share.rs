//! A connection whose buffer share fills (D3163), against a scripted other end: the steps it brought that wait are
//! dropped, it is asked anew with a have, also after it said caught up, and gets them through catch-up.

use super::*;
use crate::host::BUFFER_SHARE_STEPS;

// On two threads: taking in the 1,000 steps that waited is one step of the document host, which on a slow machine (a
// Windows runner measuring coverage) can take longer than the 3 s after which a quiet end is closed; on one thread the
// scripted end could not ping meanwhile, and closed the connection as quiet (D3164).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_connection_whose_buffer_share_fills_is_asked_anew_and_gets_the_steps_through_catch_up() {
    let scratch = Scratch::new("buffer-share");
    let steps = steps_of_a_peer(BUFFER_SHARE_STEPS + 1);
    let (mut other, _ended) = listening(scratch.documents(&steps[..1]));
    other.met().await;
    other.write(&Message::Have(have_of(&steps[..1]))).await;
    assert_eq!(other.message().await, Message::CaughtUp);
    other.write(&Message::CaughtUp).await;

    // Live, steps 2 to 1001 without step 1: they wait, and the thousandth fills the buffer share.
    for frame in frames_of(steps[2..].to_vec()) {
        other.write(&Message::Steps(frame)).await;
    }

    assert_eq!(other.message().await, Message::Have(have_of(&steps[..1])));
    other.write(&Message::Steps(steps[1..].to_vec())).await;
    other.write(&Message::Have(have_of(&steps[..1]))).await;
    let mut caught_up = Vec::new();
    while caught_up.len() < steps.len() - 1 {
        let Message::Steps(frame) = other.message().await else {
            panic!("the steps taken in, at once");
        };
        caught_up.extend(frame);
    }
    assert_eq!(ids(&caught_up), ids(&steps[1..]), "every step was taken in");
}
