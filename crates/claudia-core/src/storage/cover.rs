//! The line in which a document tells everybody who finds its file what it is (D3187, D3277). It is this device's own, and in the clear.

use crate::people::{Cover, DocumentApp};

/// What the line says.
#[derive(Clone, PartialEq, Eq)]
pub struct CoverLine {
    /// What the document is called; empty when it has no name.
    pub title: String,
    /// What it is about.
    pub description: String,
    /// Words to find it by.
    pub keywords: Vec<String>,
    /// Which app opens it.
    pub app: DocumentApp,
    /// When it was created, in whole seconds since 1970; `None` in a first copy, which knows only what it was offered with.
    pub created: Option<u64>,
    /// When this device last kept something of it, in whole seconds since 1970.
    pub changed: Option<u64>,
}

impl CoverLine {
    /// The line for `cover`, in a document of which this device kept something last at `changed`.
    #[must_use]
    pub fn of(cover: &Cover, changed: Option<u64>) -> Self {
        Self {
            title: cover.title.clone(),
            description: cover.description.clone(),
            keywords: cover.keywords.clone(),
            app: cover.app,
            created: Some(cover.created),
            changed,
        }
    }
}

impl std::fmt::Debug for CoverLine {
    /// Leaves the words out, so that they reach no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CoverLine")
            .field("app", &self.app)
            .field("created", &self.created)
            .field("changed", &self.changed)
            .finish_non_exhaustive()
    }
}
