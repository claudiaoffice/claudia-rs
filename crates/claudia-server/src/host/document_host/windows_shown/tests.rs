use claudia_core::replication::OpeningId;

use super::*;

const A: OpeningId = OpeningId::from_random(0xa);

fn dot(counter: u64) -> Dot {
    Dot { opening: A, counter }
}

fn real(counter: u64, character: char) -> ShownChar {
    ShownChar {
        id: WindowCharId::Real(dot(counter)),
        character,
    }
}

fn typed(session: u64, local: u64, character: char) -> ShownChar {
    ShownChar {
        id: WindowCharId::Provisional(ProvisionalId { session, local }),
        character,
    }
}

#[test]
fn named_renames_each_provisional_id_of_its_session_and_nothing_else() {
    let mut held = vec![
        real(1, PARAGRAPH_BREAK),
        typed(1, 1, 'h'),
        typed(1, 2, 'i'),
        typed(1, 4, '!'),
        typed(2, 1, 'x'),
    ];
    let names = [
        ProvisionalName {
            from: 1,
            to: dot(5),
            count: 2,
        },
        ProvisionalName {
            from: 4,
            to: dot(9),
            count: 1,
        },
    ];
    rename(&mut held, 1, &names);
    assert_eq!(
        held,
        [
            real(1, PARAGRAPH_BREAK),
            real(5, 'h'),
            real(6, 'i'),
            real(9, '!'),
            typed(2, 1, 'x')
        ]
    );
}

#[test]
fn a_provisional_id_named_by_no_entry_stays() {
    let mut held = vec![typed(1, 3, 'x')];
    let names = [ProvisionalName {
        from: 1,
        to: dot(5),
        count: 2,
    }];
    rename(&mut held, 1, &names);
    assert_eq!(held, [typed(1, 3, 'x')]);
}

#[test]
fn the_text_shown_is_paragraphs_of_chunks_of_following_ids() {
    let should = ShouldShow {
        characters: vec![
            real(1, PARAGRAPH_BREAK),
            real(2, 'H'),
            real(3, 'i'),
            typed(1, 1, ' '),
            typed(1, 2, 'y'),
            real(9, PARAGRAPH_BREAK),
            real(4, 'o'),
        ],
        first_paragraph: Some(dot(1)),
    };
    let text = shown_text(&should);
    assert_eq!(text.paragraphs.len(), 2);
    assert_eq!(text.paragraphs[0].id, dot(1));
    assert_eq!(
        text.paragraphs[0].chunks,
        [
            ShownChunk {
                first: WindowCharId::Real(dot(2)),
                text: "Hi".to_owned(),
            },
            ShownChunk {
                first: WindowCharId::Provisional(ProvisionalId { session: 1, local: 1 }),
                text: " y".to_owned(),
            },
        ]
    );
    assert_eq!(text.paragraphs[1].id, dot(9));
    assert_eq!(text.paragraphs[1].chunks[0].text, "o");
}

#[test]
fn characters_before_the_first_break_belong_to_its_paragraph() {
    let before = ShouldShow {
        characters: vec![real(4, 'x'), real(1, PARAGRAPH_BREAK), real(2, 'y')],
        first_paragraph: Some(dot(1)),
    };
    let text = shown_text(&before);
    assert_eq!(text.paragraphs.len(), 1);
    assert_eq!(text.paragraphs[0].chunks.len(), 2);
    assert_eq!(text.paragraphs[0].chunks[0].text, "x");
    let no_break = ShouldShow {
        characters: vec![real(4, 'x')],
        first_paragraph: Some(dot(1)),
    };
    assert_eq!(shown_text(&no_break).paragraphs[0].id, dot(1));
}
