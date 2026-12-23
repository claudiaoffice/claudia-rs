//! What the front page's list says of a document (D3099).

use claudia_core::storage::Store;

use super::DocumentHost;

/// What the list of documents says of one.
#[derive(Clone, PartialEq, Eq)]
pub struct DocumentOverview {
    /// What it is called; `None` when it has no name (D3097).
    pub name: Option<String>,
    /// When its latest step was made, in whole seconds since 1970, by the clock of the device that made it.
    pub changed: u64,
    /// How many of this device's windows are on it.
    pub windows: usize,
}

impl std::fmt::Debug for DocumentOverview {
    /// Leaves the name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DocumentOverview")
            .field("changed", &self.changed)
            .field("windows", &self.windows)
            .finish_non_exhaustive()
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The document as the list of documents shows it now.
    pub(crate) fn overview(&self) -> DocumentOverview {
        let steps = self.replica.history().steps();
        DocumentOverview {
            name: self.document_name().map(str::to_owned),
            changed: steps.iter().map(|step| step.time).max().unwrap_or_default(),
            windows: self.windows.len(),
        }
    }
}
