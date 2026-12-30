//! The lines of the history (D3119): one for each step, told to every window as the step comes to be shown, and the
//! same after a restart (`doc/specs/e18-2/typing-with-history.feature`).

use claudia_composes::{StepDescription, StepWords};
use claudia_core::replication::{AllowAll, AuthorId, OpeningId, Primitive, Primitives, Replica, Step};
use claudia_server::host::{HistoryLine, LineDescription, RequestToken, TextEdit, WindowCharId, WindowEvent, WindowId};

use super::device::{Device, Event, text_key};

const CARL: OpeningId = OpeningId::from_random(0xca11);

/// More lines than any test here makes.
const ALL: usize = 100;

fn words(text: &str) -> StepWords {
    StepWords {
        text: text.to_owned(),
        cut: false,
    }
}

fn typed(text: &str) -> LineDescription {
    LineDescription::Text(StepDescription::Typed(words(text)))
}

/// What the lines of the history say, but the one of the creating step.
fn descriptions(ana: &mut Device) -> Vec<LineDescription> {
    let mut lines = ana.host().history_lines(ALL).into_iter();
    assert_eq!(
        lines.next().map(|line| line.description),
        Some(LineDescription::Text(StepDescription::Created))
    );
    lines.map(|line| line.description).collect()
}

/// The lines `window` is told among `events`, each batch with the request that caused it.
fn listed(events: &[Event], window: WindowId) -> Vec<(Option<RequestToken>, Vec<HistoryLine>)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Window(to, WindowEvent::StepsListed { cause, lines, .. }) if *to == window => {
                Some((cause.clone(), lines.clone()))
            }
            _ => None,
        })
        .collect()
}

/// Carl's step that types `text` after `after`, having seen no lock entry of Ana's.
#[expect(clippy::panic, reason = "a helper of the tests")]
fn carls_step(ana: &Device, after: WindowCharId, text: &str) -> Step<Primitives> {
    let mut carl = Replica::new(CARL);
    for step in ana.ben.history().steps() {
        let Ok(_) = carl.receive(step.clone(), &AllowAll);
    }
    let WindowCharId::Real(after) = after else {
        panic!("a real id");
    };
    let typing = Primitives(vec![Primitive::Insert {
        sequence: text_key(),
        after: Some(after),
        text: text.to_owned(),
    }]);
    let Ok(step) = carl.make(AuthorId(3), ana.now, typing, &AllowAll) else {
        panic!("Carl's replica holds nothing");
    };
    step.clone()
}

#[test]
fn what_is_typed_gets_one_line_when_its_step_is_made_and_going_on_after_a_pause_a_second() {
    let mut ana = Device::new("history-typed", &["Dear"]);
    let window = ana.attach();
    let dear = ana.after("Dear");
    let caret = ana.type_after(window, Some(dear), " M");
    ana.type_after(window, caret, "s");
    assert_eq!(
        descriptions(&mut ana),
        [typed("Dear")],
        "the session is live: no step yet"
    );
    let events = ana.tick(103);
    let told = listed(&events, window);
    assert_eq!(told.len(), 1, "{events:?}");
    let (cause, lines) = &told[0];
    assert_eq!(*cause, None, "the pause ended it, no request");
    assert_eq!(lines.len(), 1);
    assert_eq!(
        lines[0].author_name.as_deref(),
        Some("Ana"),
        "as the people records name her"
    );
    assert_eq!((lines[0].time, lines[0].undoes), (103, None));
    assert_eq!(lines[0].description, typed(" Ms"));

    let ms = ana.after(" Ms");
    ana.type_after(window, Some(ms), " Li");
    ana.tick(106);
    assert_eq!(descriptions(&mut ana), [typed("Dear"), typed(" Ms"), typed(" Li")]);
}

#[test]
fn enter_gets_a_line_of_its_own() {
    let mut ana = Device::new("history-enter", &["-"]);
    let window = ana.attach();
    let dash = ana.after("-");
    let mut caret = Some(dash);
    for text in ["One", "¶", "Two"] {
        caret = ana.type_after(window, caret, text);
    }
    ana.tick(103);
    assert_eq!(
        descriptions(&mut ana)[1..],
        [
            typed("One"),
            LineDescription::Text(StepDescription::NewParagraph),
            typed("Two")
        ]
    );
}

#[test]
fn words_deleted_are_told_as_deleted() {
    let mut ana = Device::new("history-deleted", &["Hello world"]);
    let window = ana.attach();
    let edit = TextEdit {
        after: Some(ana.after("Hello")),
        remove: Some((ana.after("Hello "), ana.after("world"))),
        text: String::new(),
    };
    let (done, _) = ana.edit(window, edit);
    assert!(done.is_ok(), "{done:?}");
    ana.tick(103);
    assert_eq!(
        descriptions(&mut ana)[1..],
        [LineDescription::Text(StepDescription::Deleted(words(" world")))]
    );
}

/// The request that made a step is echoed to its window alone (D3011): here Enter, which ends the session before it.
#[test]
fn every_window_is_told_the_line_and_only_the_one_that_asked_its_cause() {
    let mut ana = Device::new("history-windows", &["One"]);
    let (window, other) = (ana.attach(), ana.attach());
    let one = ana.after("One");
    let caret = ana.type_after(window, Some(one), "s");
    let enter = TextEdit {
        after: caret,
        remove: None,
        text: claudia_core::replication::PARAGRAPH_BREAK.to_string(),
    };
    let token = RequestToken("7".to_owned());
    let (_, events) = ana.edit_for(window, token.clone(), enter);
    let (told, others) = (listed(&events, window), listed(&events, other));
    assert_eq!((told.len(), others.len()), (1, 1), "{events:?}");
    assert_eq!(told[0].0, Some(token));
    assert_eq!(others[0].0, None);
    assert_eq!(told[0].1, others[0].1);
    assert_eq!(told[0].1[0].description, typed("s"));
}

/// A step hidden behind a claim is not shown before the claim's release, and its line comes no sooner.
#[test]
fn a_step_hidden_behind_a_claim_gets_its_line_once_it_is_let_through() {
    let mut ana = Device::new("history-hidden", &["The quick brown fox"]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let events = ana.receive_step(&carls_step(&ana, brown, " old"));
    assert_eq!(listed(&events, window), [], "it waits");
    let events = ana.tick(103);
    let lines: Vec<_> = listed(&events, window)
        .into_iter()
        .flat_map(|(_, lines)| lines)
        .collect();
    let told: Vec<_> = lines.iter().map(|line| line.description.clone()).collect();
    assert_eq!(told.len(), 2, "{events:?}");
    assert!(
        told.contains(&typed(" red")) && told.contains(&typed(" old")),
        "{told:?}"
    );
    assert!(
        lines.iter().any(|line| line.author_name.as_deref() == Some("Writer 3")),
        "Carl's, as the people records name him"
    );
    assert_eq!(listed(&ana.tick(104), window), [], "each is told once");
}

#[test]
fn the_lines_are_the_same_after_a_restart_and_no_window_is_told_them_again() {
    let mut ana = Device::new("history-restart", &["Dear"]);
    let window = ana.attach();
    let dear = ana.after("Dear");
    ana.type_after(window, Some(dear), " Ms");
    ana.tick(103);
    let before = ana.host().history_lines(ALL);
    assert_eq!(before.len(), 3);
    ana.close();
    ana.start_again();
    assert_eq!(ana.host().history_lines(ALL), before);
    ana.attach();
    assert_eq!(ana.host().history_lines(2), before[1..], "the newest, oldest first");
    assert_eq!(ana.host().history_lines(0), []);
}

/// Names and words reach no log: what a line prints as leaves them out.
#[test]
fn a_line_prints_without_its_name_and_words() {
    let line = HistoryLine {
        step: claudia_core::replication::Dot {
            opening: CARL,
            counter: 1,
        },
        author_name: Some("Ana".to_owned()),
        time: 7,
        undoes: None,
        redoes: false,
        description: typed("secret"),
    };
    let printed = format!("{line:?}");
    assert!(printed.contains("time: 7"), "{printed}");
    assert!(!printed.contains("Ana") && !printed.contains("secret"), "{printed}");
}
