//! The page of a document (`claudia-page`), a part that every app has (D3300): what a document keeps of it, how it is read,
//! and what changing it does. The value itself, [`PageSetup`], is an exchange value, which knows neither app nor kernel.
//!
//! The whole page is one register of the document (D3287), so that of two pages chosen at once one counts, the same on every
//! device (D3037), and never half of each.

mod kept_page;

use claudia_core::replication::{Key, Primitive, Primitives, Registers, Value};
use claudia_exchange::PageSetup;

pub use kept_page::{page_from_bytes, page_to_bytes};

/// The register of the document that holds its page.
const PAGE: &str = "page";

/// The page of the document with `registers`. A document that has none has the default one, and so has one in which
/// something is kept that is no page, as only a dishonest device or a newer claudia leaves it: whoever has the same steps
/// reads the same page.
#[must_use]
pub fn page_of(registers: &Registers) -> PageSetup {
    kept(registers).unwrap_or_default()
}

/// What a step does that changes the page of the document with `registers` to `page`: nothing when that is its page already.
/// What is kept and is no page is replaced, also by the default one.
#[must_use]
pub fn set_page(registers: &Registers, page: &PageSetup) -> Primitives {
    let key = Key::of_document(PAGE);
    let is_there = match registers.value(&key) {
        Some(_) => kept(registers).as_ref() == Some(page),
        None => *page == PageSetup::default(),
    };
    if is_there {
        return Primitives::default();
    }
    Primitives(vec![registers.setting(key, Some(Value::Bytes(page_to_bytes(page))))])
}

/// Whether a step of `primitives` changed the page and nothing else.
#[must_use]
pub fn only_sets_page(primitives: &Primitives) -> bool {
    let sets_page = |primitive: &Primitive| matches!(primitive, Primitive::Set { register, .. } if *register == Key::of_document(PAGE));
    !primitives.0.is_empty() && primitives.0.iter().all(sets_page)
}

fn kept(registers: &Registers) -> Option<PageSetup> {
    match registers.value(&Key::of_document(PAGE)) {
        Some(Value::Bytes(bytes)) => page_from_bytes(bytes),
        _ => None,
    }
}
