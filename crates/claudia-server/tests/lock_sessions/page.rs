//! Changing the page on one device (E18.10): the first command that is not typing (D3304). No word typed is lost by it, and
//! asking for the page ends nobody's typing.

use claudia_composes::{StepDescription, StepWords};
use claudia_core::replication::Registers;
use claudia_exchange::{PageMargins, PageOrientation, PageSetup};
use claudia_page::page_of;
use claudia_server::host::{
    EditRefusal, HostNow, LineDescription, MadeHere, RequestToken, ShownText, TextEdit, WindowCharId, WindowEvent,
    WindowId,
};

use super::device::{Device, Event, locks, token, told};
use super::failing::{ana, character};
use crate::common::Scratch;
use crate::failing_store::{FailingStore, Then};

#[expect(clippy::unwrap_used, reason = "a helper of the tests")]
fn a5() -> PageSetup {
    PageSetup::new(
        419_528,
        595_276,
        PageOrientation::Portrait,
        PageMargins::default(),
        true,
    )
    .unwrap()
}

fn words(text: &ShownText) -> String {
    let chunks = text.paragraphs.iter().flat_map(|paragraph| &paragraph.chunks);
    chunks.map(|chunk| chunk.text.as_str()).collect()
}

/// What `events` say was made, in order: the words typed and the page.
fn steps(events: &[Event]) -> Vec<&'static str> {
    let made = events.iter().filter_map(|event| match event {
        Event::Made(MadeHere::Step(step)) => Some(if claudia_page::only_sets_page(&step.payload) {
            "page"
        } else {
            "words"
        }),
        _ => None,
    });
    made.collect()
}

/// The lines of the history `window` is told among `events`, each batch with the request that caused it.
fn listed(events: &[Event], window: WindowId) -> Vec<(Option<RequestToken>, Vec<LineDescription>)> {
    let told = events.iter().filter_map(|event| match event {
        Event::Window(to, WindowEvent::StepsListed { cause, lines, .. }) if *to == window => {
            let lines = lines.iter().map(|line| line.description.clone()).collect();
            Some((cause.clone(), lines))
        }
        _ => None,
    });
    told.collect()
}

/// Must not break: E18.10. The key risk of a command that is not typing: words typed just before it are lost, or come after
/// it.
#[test]
fn must_not_break_the_page_is_changed_after_the_words_its_window_typed() {
    let mut ana = Device::new("page-typed", &["Dear"]);
    let (window, other) = (ana.attach(), ana.attach());
    let dear = ana.after("Dear");
    let caret = ana.type_after(window, Some(dear), " Ms");
    assert!(matches!(caret, Some(WindowCharId::Provisional(_))));
    let request = RequestToken("7".to_owned());
    let (done, events) = ana.set_page(window, request.clone(), &a5());
    assert_eq!(done, Ok(()));
    assert_eq!(steps(&events), ["words", "page"]);
    assert_eq!(ana.ben_text(), "Dear Ms");
    assert_eq!(ana.ben_claims(), [], "the place is let go");
    let registers: &Registers = ana.ben.content().registers();
    assert_eq!(page_of(registers), a5(), "another device has it too");

    let window_told = told(&events, window);
    assert!(
        matches!(window_told.as_slice(), [WindowEvent::Named { .. }, WindowEvent::Page(page)] if *page == a5()),
        "{window_told:?}"
    );
    assert_eq!(told(&events, other), [WindowEvent::Page(a5())]);
    let typed = StepDescription::Typed(StepWords {
        text: " Ms".to_owned(),
        cut: false,
    });
    let lines = vec![LineDescription::Text(typed), LineDescription::ChangedPage];
    assert_eq!(listed(&events, window), [(Some(request), lines.clone())]);
    assert_eq!(listed(&events, other), [(None, lines)]);
}

#[test]
fn the_other_windows_typing_goes_on_when_the_page_changes() {
    let mut ana = Device::new("page-other-types", &["Dear"]);
    let (window, other) = (ana.attach(), ana.attach());
    let dear = ana.after("Dear");
    let caret = ana.type_after(other, Some(dear), " M");
    let (done, events) = ana.set_page(window, token(), &a5());
    assert_eq!(done, Ok(()));
    assert_eq!(steps(&events), ["page"]);
    assert_eq!(locks(&events), []);
    let going_on = ana.type_after(other, caret, "s");
    assert!(matches!(going_on, Some(WindowCharId::Provisional(_))));
    ana.tick(103);
    assert_eq!(ana.ben_text(), "Dear Ms");
}

#[test]
fn asking_for_the_page_or_the_whole_document_ends_nobodys_typing() {
    let mut ana = Device::new("page-asked", &["Dear"]);
    let (window, other) = (ana.attach(), ana.attach());
    let dear = ana.after("Dear");
    let caret = ana.type_after(window, Some(dear), " M");
    let shown = [window, other].map(|asks| {
        assert_eq!(ana.host().page(), PageSetup::default());
        ana.host().shown_document(asks)
    });
    let texts = shown.map(|shown| shown.map(|shown| (words(&shown.text), shown.page)));
    let page = PageSetup::default();
    assert_eq!(
        texts,
        [Some(("Dear M".to_owned(), page)), Some(("Dear".to_owned(), page))],
        "each as its window shows it"
    );
    let going_on = ana.type_after(window, caret, "s");
    assert!(matches!(going_on, Some(WindowCharId::Provisional(_))));
    assert_eq!(ana.host().history_lines(100).len(), 2, "no line was added");
    let version = ana.host().version_vector().clone();
    assert_eq!(
        ana.host().shown_document(window).map(|shown| shown.version_vector),
        Some(version)
    );
    ana.detach(window);
    assert_eq!(ana.host().shown_document(window), None);
}

#[test]
fn the_page_it_has_already_makes_no_step_and_no_line() {
    let mut ana = Device::new("page-same", &["Dear"]);
    let window = ana.attach();
    assert_eq!(
        ana.set_page(window, token(), &PageSetup::default()),
        (Ok(()), Vec::new())
    );
    ana.set_page(window, token(), &a5())
        .0
        .unwrap_or_else(|why| unreachable!("{why:?}"));
    assert_eq!(ana.set_page(window, token(), &a5()), (Ok(()), Vec::new()));
}

#[test]
fn the_page_and_its_line_are_there_after_a_restart() {
    let mut ana = Device::new("page-restart", &["Dear"]);
    let window = ana.attach();
    assert_eq!(ana.set_page(window, token(), &a5()).0, Ok(()));
    ana.kill();
    ana.start_again();
    ana.attach();
    assert_eq!(ana.host().page(), a5());
    let last = ana.host().history_lines(1).pop();
    let told = last.map(|line| (line.author_name, line.description));
    assert_eq!(told, Some((Some("Ana".to_owned()), LineDescription::ChangedPage)));
}

#[test]
fn a_window_let_go_changes_no_page() {
    let mut ana = Device::new("page-gone", &["Dear"]);
    let window = ana.attach();
    ana.detach(window);
    assert_eq!(
        ana.set_page(window, token(), &a5()),
        (Err(EditRefusal::DocumentClosing), Vec::new())
    );
    assert_eq!(ana.host().page(), PageSetup::default());
}

/// A store that fails, as the words before the page are made or the page itself: nothing is said to be done that is not.
#[test]
fn a_store_that_fails_changes_no_page_and_closes_the_document() {
    const NOW: HostNow = HostNow { wall_seconds: 1 };
    for typed_first in [false, true] {
        let scratch = Scratch::new(&format!("page-fails-{typed_first}"));
        let (mut host, _, text) = ana(&scratch, FailingStore::after(2, Then::Fail));
        let Some((attached, _)) = host.attach(NOW) else {
            unreachable!("Ana is signed in");
        };
        let window = attached.window;
        if typed_first {
            let edit = TextEdit {
                after: Some(character(text, 4)),
                remove: None,
                text: "!".to_owned(),
            };
            assert!(host.replace_text(window, token(), edit, NOW).0.is_ok());
        }
        let (done, output) = host.set_page(window, token(), &a5(), NOW);
        assert_eq!(done, Err(EditRefusal::DocumentClosing), "{typed_first}");
        assert!(host.store_failed());
        assert!(
            !output
                .windows
                .iter()
                .any(|(_, event)| matches!(event, WindowEvent::Page(_)))
        );
        assert_eq!(host.page(), PageSetup::default());
        let again = host.set_page(window, token(), &a5(), NOW).0;
        assert_eq!(again, Err(EditRefusal::DocumentClosing));
    }
}
