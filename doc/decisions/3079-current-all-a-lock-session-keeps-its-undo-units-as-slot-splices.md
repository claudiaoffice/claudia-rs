---
id: D3079
title: "A lock session keeps its undo and redo units as slot splices, and its saved form is format 3"
status: current
applies-to: all
date: 2026-12-19
round: "E18.1 Typing a large paste into a lock session is quadratic (Taiga #1140)"
supersedes: []
superseded-by: []
---

# D3079 · A lock session keeps its undo and redo units as slot splices, and its saved form is format 3

A lock session (D3028) keeps each undo and redo unit as the **slot splices** that take the locked text back, not as a
copy of the locked text. A slot splice names a run of slots, the slots that take its place, and the cursor; making one
gives the splice that takes it back. An undo makes a unit's splices last to first and pushes what takes them back onto
redo, and a redo does the same the other way. Typing, Backspace, Delete and deleting a range each make one splice,
recorded in the unit of their keystroke. What undo and redo bring back, and which keystrokes make a unit, stay as they
were.

When the kernel leaves out kept characters the branch no longer holds (Taiga #1115), it shifts every splice: its run
and cursor lose the characters left out before and within it, so that undo and redo bring back each state as leaving
them out of it would. Every state holds the same kept characters, since a keystroke never adds or takes away one, so
the kernel follows them from state to state without bringing any back, and when none is left out nothing changes. A
unit left with nothing to splice still brings back its cursor, and stays.

The saved session (D3067) holds the units as slot splices, so `SESSION_FORMAT` becomes 3. A session of format 2 is
refused as older, as one of format 1 is (D3126): it stays in the store, and recovery fails with
`UnsealError::OlderFormat`. None is read or migrated.

**Notes.** *Why.* A space begins an undo unit, so a paste of 32,767 characters of words made 6,554 units, each a copy:
107 million slots, 2.6 GB, and 563 MB in each `save_session`, which composes calls after every command. As slot splices
it holds 32,769 slots and saves 233 KB (`e18-1-paste-linear.md`). *Rejected.* Sharing the copies (a persistent vector)
keeps memory down but still writes every copy when saving. Turning a paste into one unit would alter what undo does.
*No migration*, as with format 2 (D3126): before the first release no saved session exists outside development.
Reading format 2 as well would be a second path to keep and test for no user. *Supersedes D3126 in part*: its note on
the saved session's format stands, with format 3 in place of 2. *Names.* "Change" and "edit" are the glossary's _avoid_ words for a command, and
"undo unit" alone names a step of the history (vocabulary), hence "slot splice" and, in the code, `SlotSplice` and
`SessionUnit`. *Fable* recommended units of reversible splices and named the unit left with nothing to splice; its
rebuild by bringing back each state took 14.9 s after three pastes, so the splices are shifted instead.

*Tests.* `crates/claudia-core/src/replication/session/model_tests.rs` compares the session with a model that keeps
copies, over random typing, deletes, moves, undos, redos and characters left out;
`a_saved_session_of_an_older_format_is_named_as_older_and_kept` in `crates/claudia-core/tests/recovery.rs`.

Agreed with the owner on 2026-12-19 (Taiga #1140): the saved session goes to format 3, and a session of format 2 is
refused as an older format.
