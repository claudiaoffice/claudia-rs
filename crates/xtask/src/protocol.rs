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

/// A folder of its own in the system's temporary folder, removed when it goes out of scope, also when a test fails.
/// For tests that write: they must never write the schema into the checkout, where the drift test reads it.
#[derive(Debug)]
pub struct TempRoot(PathBuf);

impl TempRoot {
    /// A new, empty folder, named after `purpose` and this process.
    ///
    /// # Panics
    ///
    /// When the folder cannot be made: a test cannot go on without it.
    #[must_use]
    pub fn new(purpose: &str) -> Self {
        let path = std::env::temp_dir().join(format!("xtask-{purpose}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        #[expect(
            clippy::expect_used,
            reason = "a test helper: a test cannot go on without its folder"
        )]
        fs::create_dir_all(&path).expect("a temporary folder");
        Self(path)
    }

    /// Where it is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_schema_where_the_web_reads_it() {
        let root = TempRoot::new("protocol");
        fs::create_dir_all(root.path().join("doc/protocol")).unwrap();
        let path = write_schema(root.path()).unwrap();
        assert_eq!(path, root.path().join("doc/protocol/protocol-4.schema.json"));
        assert_eq!(fs::read_to_string(&path).unwrap(), schema_text());
    }

    #[test]
    fn says_so_when_it_cannot_write() {
        let root = TempRoot::new("protocol-missing");
        assert!(write_schema(root.path()).is_err());
    }

    #[test]
    fn removes_its_folder_when_dropped() {
        let root = TempRoot::new("protocol-drop");
        let path = root.path().to_path_buf();
        drop(root);
        assert!(!path.exists());
    }
}
