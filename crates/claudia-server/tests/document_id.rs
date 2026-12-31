//! A document's id as folders and URLs write it (D3110, the owner, 2026-12-19, Taiga #1046): the creating step's dot
//! as 32 lowercase hexadecimal digits of its opening, `-`, and its counter in lowercase hexadecimal, one string for
//! each dot.

use claudia_core::replication::{Dot, OpeningId};
use claudia_server::program::DocumentId;

fn dot(opening: u128, counter: u64) -> Dot {
    Dot {
        opening: OpeningId::from_random(opening),
        counter,
    }
}

#[test]
fn a_document_id_is_written_as_its_opening_and_counter_in_hexadecimal() {
    let id = DocumentId::of_creating_step(dot(0x3f9a_0c1d_2e4b_5a69_78b0_c1d2_e3f4_0516, 1));
    assert_eq!(id.to_string(), "3f9a0c1d2e4b5a6978b0c1d2e3f40516-1");
    assert_eq!(
        DocumentId::of_creating_step(dot(0xa7a, 0x10)).to_string(),
        "00000000000000000000000000000a7a-10"
    );
    assert_eq!(
        DocumentId::of_creating_step(dot(u128::MAX, u64::MAX)).to_string(),
        "ffffffffffffffffffffffffffffffff-ffffffffffffffff"
    );
}

#[test]
fn a_document_id_reads_back_as_the_dot_it_was_written_from() {
    for creating_step in [
        dot(0, 1),
        dot(0x3f9a_0c1d_2e4b_5a69_78b0_c1d2_e3f4_0516, 1),
        dot(u128::MAX, u64::MAX),
        dot(7, 0x1f),
    ] {
        let id = DocumentId::of_creating_step(creating_step);
        let read: DocumentId = id.to_string().parse().unwrap();
        assert_eq!(read, id);
        assert_eq!(read.creating_step(), creating_step);
    }
}

/// Must not break: E18.2. The key risk of a document's id: two strings for one document would give it two folders,
/// and a peer asking by one would not find it under the other (D3086, D3161).
#[test]
fn must_not_break_a_document_id_has_one_string_and_every_other_is_refused() {
    for other in [
        "",
        "-",
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516",
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516-",
        "-1",
        "3F9A0C1D2E4B5A6978B0C1D2E3F40516-1",
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516-A",
        "3f9a0c1d2e4b5a69-1",
        "3f9a0c1d2e4b5a6978b0c1d2e3f4051-1",
        "03f9a0c1d2e4b5a6978b0c1d2e3f40516-1",
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516-01",
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516-0",
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516_1",
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516-1-1",
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516-+1",
        "+f9a0c1d2e4b5a6978b0c1d2e3f40516-1",
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516-10000000000000000",
        "3f9a0c1d2e4b5a6978b0c1d2e3f40516-1 ",
        "letter",
        "../../etc",
        "3f9a0c1d2e4b5à6978b0c1d2e3f4051-1",
    ] {
        assert!(other.parse::<DocumentId>().is_err(), "{other:?} was taken for an id");
    }
}

#[test]
fn a_string_that_is_no_document_id_is_said_to_be_none() {
    let refused = "letter".parse::<DocumentId>().unwrap_err();
    assert!(matches!(refused, claudia_server::Error::NotADocumentId));
}
