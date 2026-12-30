//! What counts as having written, when devices meet that were apart (D3207), or in a copy of a file (D3226): the one rule that
//! every place asks which decides whether two people wrote beside each other.

use claudia_core::replication::{History, Primitives, Step, VersionVector};
use claudia_page::only_sets_page;

/// Whether who made `step` wrote in it. Not if all it does is set a value of the whole document that is one for everybody,
/// wherever they work, and leaves every word as it is: two such values set apart end as one by themselves (D3037), so there
/// are no two texts to keep apart. A merge is writing, and so is a step that does anything else beside setting such a value.
///
/// The page is the only such value (D3287). Another one joins here, once it is read from main on every branch, as the page is.
pub(super) fn is_writing(step: &Step<Primitives>) -> bool {
    !only_sets_page(&step.payload)
}

/// Whether who has `theirs` lacks something of `ours`, which is here, that somebody wrote. A step that still waits for what it
/// follows counts, as nothing is known of it.
pub(super) fn lacks_what_was_written(
    theirs: &VersionVector,
    ours: &VersionVector,
    history: &History<Primitives>,
) -> bool {
    let mut has_or_needs_not = theirs.clone();
    for step in history.steps().iter().filter(|step| !is_writing(step)) {
        // Only right after what is there: nothing that was written before it is passed over. The other end may say any number.
        if step.id.counter.checked_sub(1) == Some(has_or_needs_not.last(step.id.opening)) {
            has_or_needs_not.join(&[step.last()].into_iter().collect());
        }
    }
    !has_or_needs_not.includes(ours)
}
