//! A page as bytes, in a document and in a view: JSON, in which a later version may add fields, and this one still reads
//! the rest, as for the losses of an import (D3247).

use claudia_exchange::{PageMargins, PageOrientation, PageSetup};
use serde::{Deserialize, Serialize};

/// The most bytes that are read as a page: far more than any version writes, and little enough that a dishonest device costs
/// nobody anything.
const READ_LIMIT: usize = 4096;

#[derive(Serialize, Deserialize)]
struct KeptPage {
    short_side: u32,
    long_side: u32,
    orientation: KeptOrientation,
    margins: KeptMargins,
    page_numbers: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum KeptOrientation {
    Portrait,
    Landscape,
}

#[derive(Serialize, Deserialize)]
struct KeptMargins {
    top: u32,
    right: u32,
    bottom: u32,
    left: u32,
}

/// `page` as it is kept: equal pages have equal bytes.
#[must_use]
pub fn page_to_bytes(page: &PageSetup) -> Vec<u8> {
    let PageMargins {
        top,
        right,
        bottom,
        left,
    } = page.margins();
    let kept = KeptPage {
        short_side: page.short_side(),
        long_side: page.long_side(),
        orientation: match page.orientation() {
            PageOrientation::Portrait => KeptOrientation::Portrait,
            PageOrientation::Landscape => KeptOrientation::Landscape,
        },
        margins: KeptMargins {
            top,
            right,
            bottom,
            left,
        },
        page_numbers: page.has_page_numbers(),
    };
    encode(&kept)
}

fn encode(kept: &KeptPage) -> Vec<u8> {
    #[expect(
        clippy::expect_used,
        reason = "numbers, names and a truth value always write as JSON, into memory"
    )]
    serde_json::to_vec(kept).expect("a page writes as JSON")
}

/// The page in `bytes`, which any version of claudia, or a dishonest device, wrote; `None` when they are none, or one that
/// can't be printed.
#[must_use]
pub fn page_from_bytes(bytes: &[u8]) -> Option<PageSetup> {
    if bytes.len() > READ_LIMIT {
        return None;
    }
    let kept: KeptPage = serde_json::from_slice(bytes).ok()?;
    let orientation = match kept.orientation {
        KeptOrientation::Portrait => PageOrientation::Portrait,
        KeptOrientation::Landscape => PageOrientation::Landscape,
    };
    let KeptMargins {
        top,
        right,
        bottom,
        left,
    } = kept.margins;
    let margins = PageMargins {
        top,
        right,
        bottom,
        left,
    };
    PageSetup::new(kept.short_side, kept.long_side, orientation, margins, kept.page_numbers).ok()
}
