//! From the dot of a document's creating step, which a hello names (D3161), to the id the data folder and
//! `documents` know the document by, and back: `<opening>-<counter>`, the opening id in 16 lowercase hex digits, the
//! counter in lowercase hex without leading zeros, one string per dot (the owner, 2026-12-19, Taiga #1046). The one
//! place to change when #1046's `DocumentId` comes.

use claudia_core::replication::{Dot, OpeningId};

/// The id of the document whose creating step is `dot`.
pub(crate) fn document_id(dot: Dot) -> String {
    format!("{:016x}-{:x}", u64::from_be_bytes(dot.opening.to_bytes()), dot.counter)
}

/// The dot of the creating step of the document `id`; `None` when `id` is not of that form.
pub(crate) fn creating_step(id: &str) -> Option<Dot> {
    let (opening, counter) = id.split_once('-')?;
    let lower_hex = |digits: &str| !digits.is_empty() && digits.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if opening.len() != 16 || !lower_hex(opening) || !lower_hex(counter) || counter.starts_with('0') {
        return None;
    }
    Some(Dot {
        opening: OpeningId::from_random(u64::from_str_radix(opening, 16).ok()?),
        counter: u64::from_str_radix(counter, 16).ok()?,
    })
}

#[cfg(test)]
mod tests;
