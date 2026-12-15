//! `cargo xtask protocol`: writes the schema of protocol 4 from its Rust types, for the web to generate its
//! TypeScript from (D3015).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use claudia_protocol::{SCHEMA_PATH, schema_text};

/// Writes the schema into the checkout at `root` and says where.
///
/// # Errors
///
/// When the file cannot be written.
pub fn write_schema(root: &Path) -> io::Result<PathBuf> {
    let path = root.join(SCHEMA_PATH);
    fs::write(&path, schema_text())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_schema_where_the_web_reads_it() {
        let root = std::env::temp_dir().join(format!("xtask-protocol-{}", std::process::id()));
        fs::create_dir_all(root.join("doc/protocol")).unwrap();
        let path = write_schema(&root).unwrap();
        assert_eq!(path, root.join("doc/protocol/protocol-4.schema.json"));
        assert_eq!(fs::read_to_string(&path).unwrap(), schema_text());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn says_so_when_it_cannot_write() {
        let root = std::env::temp_dir().join(format!("xtask-protocol-missing-{}", std::process::id()));
        assert!(write_schema(&root).is_err());
    }
}
