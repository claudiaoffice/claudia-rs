use super::*;

fn dot(opening: u64, counter: u64) -> Dot {
    Dot {
        opening: OpeningId::from_random(opening),
        counter,
    }
}

/// The form the owner decided on 2026-12-19 (Taiga #1046): 16 lowercase hex digits, a dash, the counter in lowercase
/// hex without leading zeros.
#[test]
fn a_documents_id_is_its_creating_steps_dot_in_hex() {
    assert_eq!(document_id(dot(0x3f9a_0c1d_2e4b_5a69, 1)), "3f9a0c1d2e4b5a69-1");
    assert_eq!(document_id(dot(0x0a7a, 0x1f)), "0000000000000a7a-1f");
    assert_eq!(
        document_id(dot(u64::MAX, u64::MAX)),
        "ffffffffffffffff-ffffffffffffffff"
    );
}

#[test]
fn an_id_gives_back_its_dot() {
    for each in [
        dot(0x3f9a_0c1d_2e4b_5a69, 1),
        dot(0x0a7a, 0x1f),
        dot(u64::MAX, u64::MAX),
        dot(0, 0x10),
    ] {
        assert_eq!(creating_step(&document_id(each)), Some(each));
    }
}

/// One string per dot: anything else is no document's id.
#[test]
fn a_string_of_another_form_names_no_creating_step() {
    for other in [
        "letter",
        "",
        "-1",
        "0000000000000a7a",
        "0000000000000a7a-",
        "0000000000000a7a-0",
        "0000000000000a7a-01",
        "0000000000000A7A-1",
        "0000000000000a7a-1F",
        "000000000000a7a-1",
        "00000000000000a7a-1",
        "0000000000000a7a-1-1",
        "0000000000000a7a-10000000000000000",
        "0000000000000g7a-1",
        "+000000000000a7a-1",
        "0000000000000a7a-+1",
    ] {
        assert_eq!(creating_step(other), None, "{other}");
    }
}
