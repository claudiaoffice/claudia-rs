//! A step can come before one it follows (D3265): it is kept, and delivered in a later meeting maybe. That somebody wrote in a
//! copy too is told also then (D3266).

use claudia_server::host::{CatchUpPart, Have, WindowEvent};

use crate::pair::{Pair, SOMEBODY, Who};

const TEXT: &str = "The quick brown fox jumps over the lazy dog";

/// Must not break: E18.13. Somebody else's device passes on the end of what Ben wrote in a copy, without its beginning, and
/// Ana's is started again. By the time his own brings the beginning, her document has met another device, and what came first
/// was here already: she would never be told of his words.
#[test]
fn must_not_break_she_is_told_when_the_beginning_of_what_he_wrote_comes_in_a_later_meeting() {
    let mut pair = Pair::new("kept-too-early", &[TEXT]);
    pair.ben_copies_anas_file();
    pair.grace_over(Who::Ben);
    pair.types_after(Who::Ben, "brown", " red");
    pair.kill_and_start_again(Who::Ben);
    pair.types_after(Who::Ben, "red", " big");
    pair.types_after(Who::Ana, "lazy", " old");
    pair.ana.take_told();

    let anas = pair.ana.host().have();
    let from_ben = pair.attach_another(Who::Ben, anas.clone());
    let CatchUpPart::LastSteps(his) = pair.ben.host().catch_up(from_ben, &anas, 0).unwrap() else {
        panic!("a few steps are one part");
    };
    pair.ben.host().detach_connection(from_ben);
    let [first, second] = his.as_slice() else {
        panic!("two steps: {his:?}");
    };
    assert_ne!(first.id.opening, second.id.opening);

    // Somebody's device has his second step only, and says it is caught up.
    let theirs = Have {
        steps: anas.steps.lasts().chain([second.id]).collect(),
        ..anas
    };
    let somebody = pair.attach_to(Who::Ana, SOMEBODY.device, theirs);
    let now = pair.time();
    pair.ana.host().receive(Some(somebody), second, now).unwrap();
    pair.caught_up_on(Who::Ana, somebody);
    pair.ana.host().detach_connection(somebody);
    assert_eq!(pair.ana.host().branches().others, []);
    pair.kill_and_start_again(Who::Ana);
    pair.ana.take_told();

    pair.link();

    let told = pair.ana.take_told();
    let told = told
        .iter()
        .filter(|event| matches!(event, WindowEvent::OtherWroteApart(_)));
    assert_eq!(told.count(), 1);
    assert_eq!(pair.ana.host().branches().others.len(), 1);
    assert_eq!(pair.text(Who::Ana), TEXT.replace("lazy", "lazy old"));
}
