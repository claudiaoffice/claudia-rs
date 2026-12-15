---
id: D3026
title: "M1 serves the vertical slice first; the PyO3 loop moves to M4"
status: current
applies-to: all
date: 2026-12-15
round: "E18.1 Kernel design: grilling of #1008"
supersedes: []
superseded-by: []
---

# D3026 · M1 serves the vertical slice first; the PyO3 loop moves to M4

M1 builds what the first milestone a person can use needs: typing in composes, seen live in another replica, or merged in after offline work (M3). Its tasks go in this order: ids, steps and the causal buffer (#1009); the text sequence (#1010); registers, position keys, parents, row and column ids (#1011); storage (#1015); convergence tests (#1016); branches (#1013); undo (#1012); locks (#1014). The PyO3 loop for CSS, the style book, palette and numbering (#1017) moves to E18.4, where styles are built.

**Notes.** Applying a paragraph style in M3 is a register set by style id; nothing in the slice validates CSS. Undo and locks stay in M1 because pending steps and inverses shape the apply path. The review found that only `css.py` and `looks.py` fit D3016's whole-module shim (`doc/notes/rust-rethink/core.md`). The story's acceptance changes accordingly; proposed on the story. Grilling of #1008, Q6 and Q9.
