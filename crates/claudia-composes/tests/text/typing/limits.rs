//! A session whose result would be over a limit of D3163 is not ended: the ending says which limit, as the kernel
//! does where a step is made.

use claudia_composes::TypingFailure;
use claudia_core::replication::{AllowAll, Dot, MakeError, OpeningId, Primitives, Step};
use claudia_core::storage::{OverLimit, PARENTS_LIMIT};

use super::{command, kept, two_paragraphs, typing};
use crate::common::HER;

#[test]
fn a_session_whose_result_would_have_more_parents_than_the_limit_is_not_ended() {
    let (mut ana, _) = two_paragraphs();
    let mut typing = typing();
    let typed = typing.replace_text(&mut ana, &command(HER, Some(kept(12)), None, "!"), 1, &AllowAll);
    assert!(typed.is_ok());
    let creating = ana.history().creating_step().expect("a compose has its creating step");
    for number in 0..PARENTS_LIMIT {
        let opening = OpeningId::from_random((0x1_0000 + u64::try_from(number).expect("a small number")).into());
        let at_once = Step {
            id: Dot { opening, counter: 1 },
            author: HER,
            time: 0,
            parents: vec![creating],
            branch: creating,
            undoes: None,
            lamport: 2,
            payload: Primitives::default(),
        };
        ana.receive(at_once, &AllowAll).expect("the store keeps the step");
    }

    let refused = typing.end_session(&mut ana, 2, &AllowAll).map(|_| ());

    let why = refused.map_err(|error| error.why);
    assert_eq!(
        why,
        Err(TypingFailure::Make(MakeError::Limit(OverLimit::Parents(
            PARENTS_LIMIT + 1
        ))))
    );
}
