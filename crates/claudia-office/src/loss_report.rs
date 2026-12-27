//! What an import or export loses, as a person reads it (D3242).

use std::collections::BTreeMap;

use crate::{Loss, LossEffect, LossKind};

/// The losses of one import or export: one line for each kind that is gone, then one for each that is changed. It is the
/// same in whatever order the losses were found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LossReport {
    lines: BTreeMap<(LossEffect, LossKind), Loss>,
}

impl LossReport {
    /// Adds `loss`: to the line of its kind and effect, if there is one, with their counts together.
    pub fn add(&mut self, loss: Loss) {
        let line = (loss.effect(), loss.kind());
        if let Some(known) = self.lines.get_mut(&line) {
            known.take_in(loss);
        } else {
            self.lines.insert(line, loss);
        }
    }

    /// Its lines: what is gone before what is changed, and the kinds in the order of [`LossKind`].
    pub fn losses(&self) -> impl Iterator<Item = &Loss> {
        self.lines.values()
    }

    /// Whether everything comes along as it is.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

impl Extend<Loss> for LossReport {
    fn extend<T: IntoIterator<Item = Loss>>(&mut self, losses: T) {
        for loss in losses {
            self.add(loss);
        }
    }
}

impl FromIterator<Loss> for LossReport {
    fn from_iter<T: IntoIterator<Item = Loss>>(losses: T) -> Self {
        let mut report = Self::default();
        report.extend(losses);
        report
    }
}
