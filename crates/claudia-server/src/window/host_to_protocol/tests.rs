use claudia_core::replication::{Dot, OpeningId};
use claudia_protocol::command_event::RequestId;
use claudia_protocol::errors::ErrorCode;
use claudia_protocol::text::{CharId, CharRange, ParagraphId};
use claudia_protocol::text_events::TextEvent;
use claudia_protocol::text_methods::ReplaceText;

use super::*;
use crate::host::{Holder, ProvisionalId, ProvisionalName, ShownChunk, ShownParagraph};

const OPENING: OpeningId = OpeningId::from_random(0x3f9a_0c1d_2e4b_5a69_78b0_c1d2_e3f4_0516);

fn dot(counter: u64) -> Dot {
    Dot {
        opening: OPENING,
        counter,
    }
}

fn real(counter: u64) -> WindowCharId {
    WindowCharId::Real(dot(counter))
}

fn provisional(session: u64, local: u64) -> WindowCharId {
    WindowCharId::Provisional(ProvisionalId { session, local })
}

fn wire(series: &str, counter: u32) -> CharId {
    CharId(series.to_owned(), counter)
}

#[test]
fn a_real_id_names_its_opening_in_16_lowercase_hexadecimal_digits_and_its_counter() {
    assert_eq!(char_id(real(17)), wire("3f9a0c1d2e4b5a6978b0c1d2e3f40516", 17));
    let small = WindowCharId::Real(Dot {
        opening: OpeningId::from_random(0xab),
        counter: 1,
    });
    assert_eq!(char_id(small), wire("000000000000000000000000000000ab", 1));
}

#[test]
fn a_provisional_id_names_its_session_as_the_id_series_tilde_k() {
    assert_eq!(char_id(provisional(2, 5)), wire("~2", 5));
}

#[test]
fn an_id_read_from_a_window_is_the_one_written() {
    for id in [
        real(1),
        real(u64::from(u32::MAX)),
        provisional(1, 1),
        provisional(12, 300),
    ] {
        assert_eq!(window_char_id(&char_id(id)), Ok(id));
    }
}

#[test]
fn an_id_of_another_spelling_is_refused() {
    for series in [
        "3F9A0C1D2E4B5A69",
        "3f9a0c1d2e4b5a6",
        "3f9a0c1d2e4b5a690",
        "~",
        "~x",
        "~-1",
        "",
        "+f9a0c1d2e4b5a69",
    ] {
        assert_eq!(window_char_id(&wire(series, 1)), Err(BadCharId), "{series}");
    }
    assert_eq!(window_char_id(&wire("~0", 1)), Err(BadCharId), "sessions count from 1");
    assert_eq!(window_char_id(&wire("~01", 1)), Err(BadCharId), "one spelling");
    assert_eq!(
        window_char_id(&wire("~1", 0)),
        Err(BadCharId),
        "characters count from 1"
    );
}

#[test]
fn replace_text_becomes_the_hosts_edit_with_its_ends_and_the_head_of_the_text() {
    let request = ReplaceText {
        after: None,
        remove: Some(CharRange {
            from: wire("3f9a0c1d2e4b5a6978b0c1d2e3f40516", 8),
            to: wire("~2", 2),
        }),
        text: "x".to_owned(),
    };
    assert_eq!(
        text_edit(request),
        Ok(TextEdit {
            after: None,
            remove: Some((real(8), provisional(2, 2))),
            text: "x".to_owned(),
        })
    );
    let typing = ReplaceText {
        after: Some(wire("~1", 3)),
        remove: None,
        text: "y".to_owned(),
    };
    assert_eq!(
        text_edit(typing),
        Ok(TextEdit {
            after: Some(provisional(1, 3)),
            remove: None,
            text: "y".to_owned(),
        })
    );
    let bad = ReplaceText {
        after: Some(wire("r1", 1)),
        remove: None,
        text: String::new(),
    };
    assert_eq!(text_edit(bad), Err(BadCharId));
}

#[test]
fn a_request_id_survives_as_a_token_a_number_and_a_string_kept_apart() {
    let number = request_token(&RequestId::Number(7));
    let text = request_token(&RequestId::Text("7".to_owned()));
    assert_ne!(number, text);
    assert_eq!(request_id(&number), Some(RequestId::Number(7)));
    assert_eq!(request_id(&text), Some(RequestId::Text("7".to_owned())));
    assert_eq!(request_id(&RequestToken("{".to_owned())), None);
}

#[test]
fn a_text_event_carries_its_cause_once_and_its_operations_in_order() {
    let operations = vec![
        ShownTextOperation::Delete {
            char_ranges: vec![(real(8), provisional(2, 2))],
        },
        ShownTextOperation::Insert {
            after: Some(real(7)),
            chunk: ShownChunk {
                first: provisional(2, 3),
                text: "x".to_owned(),
            },
        },
        ShownTextOperation::ParagraphBreak {
            after: None,
            paragraph: dot(40),
        },
    ];
    let batch = text_event_batch(Some(&request_token(&RequestId::Number(3))), &operations);
    assert_eq!(batch.cause, Some(RequestId::Number(3)));
    assert_eq!(
        batch.operations,
        [
            TextEvent::Delete {
                char_ranges: vec![CharRange {
                    from: wire("3f9a0c1d2e4b5a6978b0c1d2e3f40516", 8),
                    to: wire("~2", 2),
                }],
            },
            TextEvent::Insert {
                after: Some(wire("3f9a0c1d2e4b5a6978b0c1d2e3f40516", 7)),
                chunk: claudia_protocol::text::TextChunk {
                    series: "~2".to_owned(),
                    start: 3,
                    text: "x".to_owned(),
                    author: None,
                    via: None,
                    language: None,
                },
            },
            TextEvent::Paragraph {
                after: None,
                paragraph: ParagraphId(wire("3f9a0c1d2e4b5a6978b0c1d2e3f40516", 40)),
                style: StyleId(PARAGRAPH_STYLE.to_owned()),
            },
        ]
    );
    assert_eq!(text_event_batch(None, &[]).cause, None);
}

#[test]
fn named_says_the_sessions_id_series_and_each_run_as_a_real_id() {
    let names = [
        ProvisionalName {
            from: 1,
            to: dot(5),
            count: 5,
        },
        ProvisionalName {
            from: 8,
            to: dot(12),
            count: 2,
        },
    ];
    let event = named_event(3, &names);
    assert_eq!(event.series.0, "~3");
    assert_eq!(event.ids.len(), 2);
    assert_eq!(event.ids[1].from, 8);
    assert_eq!(event.ids[1].to, wire("3f9a0c1d2e4b5a6978b0c1d2e3f40516", 12));
    assert_eq!(event.ids[1].count, 2);
}

#[test]
fn the_text_a_window_is_shown_becomes_paragraphs_of_text_chunks() {
    let text = ShownText {
        paragraphs: vec![ShownParagraph {
            id: dot(1),
            chunks: vec![
                ShownChunk {
                    first: real(2),
                    text: "Hi ".to_owned(),
                },
                ShownChunk {
                    first: provisional(1, 1),
                    text: "you".to_owned(),
                },
            ],
        }],
    };
    let [paragraph] = paragraphs(&text).try_into().unwrap();
    assert_eq!(paragraph.id, ParagraphId(wire("3f9a0c1d2e4b5a6978b0c1d2e3f40516", 1)));
    assert_eq!(paragraph.style, StyleId(PARAGRAPH_STYLE.to_owned()));
    assert_eq!(paragraph.chunks[0].series, "3f9a0c1d2e4b5a6978b0c1d2e3f40516");
    assert_eq!(paragraph.chunks[1].series, "~1");
    assert_eq!(paragraph.chunks[1].start, 1);
    assert_eq!(paragraph.chunks[1].text, "you");
}

#[test]
fn each_refusal_has_its_code_and_a_locked_one_says_whether_it_is_the_own_other_window_and_names_who_when_known() {
    let not_found = protocol_error(&EditRefusal::NotFound, "Ana");
    assert_eq!(
        protocol_error(&EditRefusal::NoKeysYet, "Ana").code,
        ErrorCode::WaitsForKeys
    );
    assert_eq!(
        protocol_error(&EditRefusal::NotBuilt, "Ana").code,
        ErrorCode::NotInThisBuild
    );
    assert_eq!(
        protocol_error(&EditRefusal::NotAllowed, "Ana").code,
        ErrorCode::Forbidden
    );
    assert_eq!((not_found.code, not_found.own_window), (ErrorCode::NotFound, None));
    assert_eq!(
        protocol_error(&EditRefusal::DocumentClosing, "Ana").code,
        ErrorCode::NotSaved
    );
    let other_window = protocol_error(
        &EditRefusal::Locked {
            holder: Holder::OtherWindow,
        },
        "Ana",
    );
    assert_eq!(other_window.code, ErrorCode::Locked);
    assert_eq!(
        (other_window.held_by, other_window.own_window),
        (Some(User("Ana".to_owned())), Some(true))
    );
    let person = protocol_error(
        &EditRefusal::Locked {
            holder: Holder::Person {
                opening: OPENING,
                name: Some("Ben".to_owned()),
            },
        },
        "Ana",
    );
    assert_eq!(person.code, ErrorCode::Locked);
    assert_eq!(
        (person.held_by, person.own_window),
        (Some(User("Ben".to_owned())), Some(false))
    );
    assert_ne!(person.message, other_window.message);
    let unnamed = protocol_error(
        &EditRefusal::Locked {
            holder: Holder::Person {
                opening: OPENING,
                name: None,
            },
        },
        "Ana",
    );
    assert_eq!((unnamed.held_by, unnamed.own_window), (None, Some(false)));
}

#[test]
fn the_cursor_is_the_carets_id_or_null_at_the_head() {
    assert_eq!(
        cursor(&EditDone {
            caret: Some(provisional(1, 4))
        }),
        Some(wire("~1", 4))
    );
    assert_eq!(cursor(&EditDone { caret: None }), None);
}

#[test]
fn a_step_or_branch_is_named_by_its_dot_in_hexadecimal_and_its_whole_counter() {
    assert_eq!(dot_id(dot(30)), "3f9a0c1d2e4b5a6978b0c1d2e3f40516-1e");
    assert_eq!(
        dot_id(dot(u64::from(u32::MAX) + 1)),
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516-100000000"
    );
}

#[test]
fn waiting_names_its_step_and_neither_region_nor_holder_yet() {
    let waiting = waiting_event(dot(30));
    assert_eq!(waiting.step.0, "3f9a0c1d2e4b5a6978b0c1d2e3f40516-1e");
    assert_eq!((waiting.region, waiting.held_by), (None, None));
}

#[test]
fn connected_says_both() {
    let event = connected_event(false, true);
    assert_eq!((event.connected, event.apart), (false, true));
}

#[test]
fn the_notes_name_the_other_or_another_device() {
    let waited = other_waited_event(dot(4), Some("Ben"));
    assert_eq!(waited.step.0, "3f9a0c1d2e4b5a6978b0c1d2e3f40516-4");
    assert_eq!(waited.user.map(|user| user.0), Some("Ben".to_owned()));
    assert_eq!(other_waited_event(dot(4), None).user, None);
    let bens = OtherWrote {
        branch: dot(9),
        author_name: Some("Ben".to_owned()),
        on_main: false,
        together: false,
    };
    let branch = offline_branch_event(&bens).branch;
    assert_eq!(branch.id.0, "3f9a0c1d2e4b5a6978b0c1d2e3f40516-9");
    assert_eq!(branch.kind, BranchKind::Offline);
    assert_eq!(branch.label, "Ben");
    assert!(!branch.active);
    assert_eq!((branch.forked_from, branch.head), (None, None));
    let unnamed = OtherWrote {
        author_name: None,
        ..bens
    };
    assert_eq!(offline_branch_event(&unnamed).branch.label, ANOTHER_DEVICE);
}

/// When the other wrote on main, the note's kind is main (the owner, 2026-12-20), by main's own id, never `main`.
#[test]
fn a_note_of_work_on_main_is_of_kind_main_by_mains_own_id() {
    let anas = OtherWrote {
        branch: dot(1),
        author_name: Some("Ana".to_owned()),
        on_main: true,
        together: false,
    };
    let branch = offline_branch_event(&anas).branch;
    assert_eq!(branch.kind, BranchKind::Main);
    assert_eq!(branch.id.0, "3f9a0c1d2e4b5a6978b0c1d2e3f40516-1");
    assert_eq!(branch.label, "Ana");
    assert!(!branch.active);
}

/// `branches` lists main, the author's own branch active when they are on one, and each other device's branch as its
/// note names it (the owner, 2026-12-20).
#[test]
fn branches_list_main_the_own_branch_and_the_others_notes() {
    let on_main = branches(
        &KnownBranches {
            own: None,
            others: Vec::new(),
        },
        "Ana",
    );
    assert_eq!(on_main.len(), 1);
    assert_eq!(
        (on_main[0].id.0.as_str(), on_main[0].kind, on_main[0].active),
        ("main", BranchKind::Main, true)
    );
    assert_eq!(on_main[0].label, MAIN_LABEL);
    let bens = OtherWrote {
        branch: dot(9),
        author_name: None,
        on_main: false,
        together: false,
    };
    let kept = branches(
        &KnownBranches {
            own: Some(dot(5)),
            others: vec![bens.clone()],
        },
        "Ana",
    );
    assert_eq!(kept.len(), 3);
    assert!(!kept[0].active, "main is not where she works");
    assert_eq!(
        (
            kept[1].id.0.as_str(),
            kept[1].kind,
            kept[1].label.as_str(),
            kept[1].active
        ),
        ("3f9a0c1d2e4b5a6978b0c1d2e3f40516-5", BranchKind::Offline, "Ana", true)
    );
    assert_eq!(kept[2], offline_branch_event(&bens).branch);
}

#[test]
fn a_counter_past_32_bits_is_clamped() {
    assert_eq!(
        char_id(real(u64::from(u32::MAX) + 1)),
        wire("3f9a0c1d2e4b5a6978b0c1d2e3f40516", u32::MAX)
    );
}

#[test]
fn another_devices_window_preview_and_held_words_are_named_apart_from_the_devices_own_with_their_authors_name() {
    let series = "3f9a0c1d2e4b5a6978b0c1d2e3f40516";
    let place = WindowPlace {
        window: PlaceWindow::OtherDevice(PeerWindow {
            opening: OPENING,
            window: 2,
            id: 0x8000_0000,
            name: Some("Ben".to_owned()),
        }),
        caret: Some(TextAnchor::After(dot(4))),
        selection: None,
    };
    let unnamed = WindowPlace {
        window: PlaceWindow::OtherDevice(PeerWindow {
            opening: OPENING,
            window: 3,
            id: 0x8000_0001,
            name: None,
        }),
        caret: Some(TextAnchor::Start),
        selection: None,
    };
    let people = people_event(&[place, unnamed], "Ana");
    assert_eq!(people.items[0].id, "2147483648", "the number the device names it by");
    assert_eq!(people.items[0].user, Some(User("Ben".to_owned())));
    assert!(!people.items[0].own_window);
    assert_eq!(people.items[1].user, None, "another device, not named");
    let after = people
        .items
        .iter()
        .map(|item| item.caret.as_ref().map(|caret| caret.after.is_some()));
    assert!(
        after.eq([Some(true), Some(false)]),
        "at the start of the text it is after nothing"
    );
    let preview = TypingPreview {
        id: PreviewId::Claim(dot(9)),
        typist: Typist::OtherDevice(Some("Ben".to_owned())),
        after: None,
        char_range: None,
        text: "red".to_owned(),
        caret: 3,
    };
    let previews = previews_event(&[preview], "Ana");
    assert_eq!(previews.items[0].id, format!("{series}-9"));
    assert_eq!(previews.items[0].user, Some(User("Ben".to_owned())));
    assert!(!previews.items[0].own_window);
    let held = HeldWords {
        holder: HeldBy::OtherDevice {
            claim: dot(9),
            name: None,
        },
        after: Some(dot(1)),
        stretch: Some((dot(2), dot(4))),
    };
    let held = held_event(&[held], "Ana");
    assert_eq!(held.items[0].id, format!("{series}-9"), "named as its preview is");
    assert_eq!((held.items[0].user.clone(), held.items[0].own_window), (None, false));
}

#[test]
fn a_window_of_another_device_joins_and_leaves_by_the_number_the_device_names_it_by() {
    let person = crate::host::PeerPerson {
        id: 0x8000_0000,
        name: "Ben".to_owned(),
        colour: "#2f7ec4".to_owned(),
    };
    assert_eq!(
        peer_person(&person),
        claudia_protocol::session::Person {
            id: claudia_protocol::ids::ConnectionId(0x8000_0000),
            user: User("Ben".to_owned()),
            color: "#2f7ec4".to_owned(),
        }
    );
    assert_eq!(
        left_event(&person),
        claudia_protocol::session_events::LeftEvent {
            id: claudia_protocol::ids::ConnectionId(0x8000_0000),
            user: User("Ben".to_owned()),
        }
    );
}
