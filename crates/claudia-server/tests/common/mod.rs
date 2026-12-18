//! What the tests share.

use std::path::{Path, PathBuf};

/// A folder of its own for one test, deleted when the test ends.
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    /// An empty folder's path for the test named `test`; the folder itself is not made.
    pub(crate) fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    /// The folder.
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
