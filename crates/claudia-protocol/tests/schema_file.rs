//! The schema kept in the repository, from which the web's TypeScript is generated (D3015).

use std::fs;
use std::path::Path;

use claudia_protocol::{SCHEMA_PATH, schema_text};

/// Must not break: E18.0. The key risk of one source for the protocol's types: the schema the web's types are
/// generated from says something else than the Rust types, and the two sides drift apart unnoticed.
#[test]
fn must_not_break_the_kept_schema_is_what_the_rust_types_say() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(SCHEMA_PATH);
    let kept = fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(
        kept == schema_text(),
        "{SCHEMA_PATH} is not what the Rust types say: run `cargo xtask protocol`, then `npm run protocol` in web/"
    );
}
