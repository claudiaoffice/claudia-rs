---
id: D3063
title: "A pending step is decided from the steps and the lock stream alone; the step format does not change"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: locks on every copy (#1014), proposal P4, written as a decision in #1023"
supersedes: []
superseded-by: []
---

# D3063 · A pending step is decided from the steps and the lock stream alone; the step format does not change

A step made on a branch (not brought in by a merge) is pending behind a claim when the claim covers the branch, did not
lose (D3062), holds an id the step touches (D3064), is not of the step's claimant (author and device), and had not seen
the step by its parents; and the claim's release is not here, or the step is stamped at or before it. Without the
release the step is hidden (`Pending::Hidden`): not applied, no head, and it passes on nothing it had seen. With it
(`Pending::After`), its sets stand at the release's timestamp plus one, the device breaking ties; its text keeps its own
timestamp, as text merges by ids (decision 25). Behind several released claims the latest release counts; hidden wins
over made after. Whether the step had seen the claim is not checked: a step stamped after the release is not pending
once the release is here, and a step that knew the claim and ignored it is pending, as a dishonest one should be. A step
made after a release that has not reached some replica is hidden there until it does. A merge is judged as a whole, by
what it and the steps it brings in touch; only the merge is pending. A branch restored from a checkpoint and not started
yet has no claims. When a claim or a release is delivered, the branch views whose judgement it changes are made again
from the history; a step alone never changes how an earlier step is judged.

**Notes.** Proposal P4 of `e18-1-locks.md`. A lock version vector in every step, to check whether it had seen the claim,
was rejected: it changes the step format and breaks with pruning. *Fable:* judging brought-in steps by their own
timestamps diverges once a replica prunes, hence the merge judged whole; a hidden step must be no head, else a removal
made there "had seen" it and crosses nothing. Agreed after these fixes. Code: `locks/pending.rs`, `branch.rs`,
`replicated.rs`. Agreed with the owner on 2026-12-17 (Taiga #1023).
