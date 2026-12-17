---
id: D3057
title: "The host keeps which branch each person is on; a restore is a branch from heads"
status: current
applies-to: all
date: 2026-12-16
round: "E18.1 Kernel: branches, offline work, restores, crossed removals (#1013)"
supersedes: []
superseded-by: []
---

# D3057 · The host keeps which branch each person is on; a restore is a branch from heads

Which branch each person is on is held above the kernel, by the host: switching makes no step (D3036) and the kernel
stores nothing for it. A step is made on a branch named to `Replica::make_on`, a merge with `Replica::merge`, and a
branch is read with `Replica::branch`; `Replica::make` and `Replica::content` are main's. A branch is `Main`, `Id(dot)`
or `From(heads)`: a branch not started yet, such as a checkpoint being restored (P2P design, decision 20) or the branch
after a crossed removal (D3058), which holds what its heads had seen and themselves. `Id(dot)` holds the steps made on
the branch that `dot` started, and what they had seen. The first step made on it starts it, and its id is that step's. A
checkpoint is a set of heads, not a version vector, since the steps of a version vector may lie on several branches.

**Notes.** Kept in the replica, the active branch would not survive opening, so the host would hold it anyway, and
the replica would be a second source of it; a map can be added later, removing one would break callers. Two people
who restore one checkpoint get two branches; another person can switch to a restored branch once its first step
came. What a held lock does when its claimant switches is #1014's. Second opinion (Fable) agreed with keeping it in the
host. Supersedes D3029 in part (2026-12-17, Taiga #1083): a checkpoint is a set of heads, not a version vector as D3029
says; version vectors still serve sync.
