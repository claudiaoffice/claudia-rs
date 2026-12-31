# Protocol 4: the protocol between the core and its clients

**Status: agreed with the owner, 2026-12-15 (parts 1, 2 and 3).** Protocol 4 is what the Rust core speaks to the web UI and the
desktop shells. It is protocol 3 of the Python server (`doc/transition/3-claudia-protocol-3.json`, frozen at 52af93e)
changed where the peer-to-peer design (`doc/transition/1-claudia-local-first-p2p-redesign.md`) requires it, and typed
throughout. The Python server never speaks it (transition plan, principle 2).

| Part                       | What                                                                                      | State   |
| -------------------------- | ----------------------------------------------------------------------------------------- | ------- |
| 1. The rules               | What changes for every method, as decisions D3005–D3012                                   | agreed  |
| 2. Every method            | Each of the 286 methods of protocol 3: kept, changed or dropped, and by which rule        | agreed  |
| 3. The methods of M2, M3   | Parameters, answers and events of the 48 methods the vertical slice needs, typed in full | agreed  |

The methods of M4 to M10 get their types in the rethink of their milestone, when the module behind them is rebuilt.
This document is a design for review, not a second source of types: the Rust types of `claudia-protocol` implement it
and derive its JSON Schema, kept beside this file as `protocol-4.schema.json`, and the web's TypeScript is generated
from that schema (D3014, D3015).

Out of scope, each with its own version and document: the protocol between peers (M9), the administration routes of a
shared server (M11), and the contract between the page and the desktop shells
(`clients/contract/shell-contract.v1.schema.json` in the source).

## Part 1: the rules

Agreed with the owner on 2026-12-15. Each rule is a decision; the decision holds it in full, with its reasons.

| Rule | Decision | In short |
| ---- | -------- | -------- |
| R1   | D3005    | The framing of protocol 3 stays: JSON frames, one answer per request, events before the answer, `hello` first, the same close codes |
| R2   | D3006    | Version 4; the welcome says which versions the core speaks; additions an older client may ignore raise a minor version |
| R3   | D3007    | Everything a command addresses is named by an id the core made, an opaque string; an ordered place is "after this id"; a character's id is `[series, counter]`, counted within an id series (D3013, D3135) |
| R4   | D3008    | One anchor type for "where" (after a character, a cell, a place on a slide) instead of positions; numbers only in viewport reads |
| R5   | D3009    | The 15 methods whose parameters differ per app get one shape each |
| R6   | D3010    | No `base`, no `revision`, no `stale`: a command answers with an opaque `version`; the restore consensus goes |
| R7   | D3011    | Every answer and event has a declared type; text events are id operations; an event a request caused carries its `id` as `cause` |
| R8   | D3012    | The error codes stay but `stale`; a step that waits behind a lock answers `waiting: true`, with the events `waiting`, `released` and `offline_branch` |

## Part 2: every method

Every method of protocol 3, grouped by the milestone that builds it (as `doc/transition/4-rust-port-methods.md`).
**Kept**: its parameters stay as they are. **Changed**: by the rules named. **Dropped**: not in protocol 4.

Two rules apply to every method and are not repeated below: each gets a declared answer type (D3011), and an answer
that carried `revision` carries `version` instead (D3010). The table classifies methods by what they take. What an
answer carries is settled when it is typed: in part 3 for M2 and M3, in the rethink of its milestone for the others,
where an answer that names positions names ids instead (D3008).

286 methods: 114 kept, 163 changed, 9 dropped. D3008 (anchors instead of positions) applies to 43, D3009 (one shape) to
15, D3010 (no `base`) to 144.

Two methods that protocol 3 flags as positional by their description are not: `ai_consent` (the word "history") and
`rotate_object` (an "anchor cell" it does not take). Methods that overlap (`set_text` and `write_words`,
`restack_object` and `restack_objects`) are noted; whether to merge them is decided in their rethink, not here.

### M2 · Server shell, session and history (27)

| Method | Apps | Effect | Becomes | Rules | Note |
| ------ | ---- | ------ | ------- | ----- | ---- |
| `answer_restore` | all | history | dropped | — | no consent among editors any more |
| `branches` | all | read | kept | — |  |
| `changes_since` | all | read | dropped | — | replaced by peer sync; the web names it only in its list of requests allowed during replay and never calls it |
| `chat` | all | shared | kept | — |  |
| `chat_log` | all | read | kept | — |  |
| `checkpoints` | all | view | kept | — |  |
| `discard_side_history` | all | history | kept | — |  |
| `history` | all | read | kept | — |  |
| `lock` | all | shared | kept | — |  |
| `log` | all | view | kept | — |  |
| `peek_branch` | all | read | kept | — |  |
| `peek_revision` | all | read | kept | — |  |
| `ping` | all | read | kept | — |  |
| `presence` | all | read | kept | — |  |
| `propose_restore` | all | history | dropped | — | a restore is a personal branch (peer-to-peer design, decision 20) |
| `propose_restore_step` | all | history | dropped | — | as propose_restore |
| `propose_switch` | all | history | dropped | — | as propose_restore |
| `redo` | all | history | kept | — |  |
| `restore_policy` | all | read | dropped | — | as answer_restore |
| `roster` | all | read | kept | — |  |
| `save_checkpoint` | all | shared | kept | — |  |
| `set_locale` | all | private | kept | — |  |
| `set_restore_policy` | all | shared | dropped | — | as answer_restore |
| `snapshot` | all | view | kept | — | the window never calls it: keep for the AI, merge or drop in the rethink |
| `undo` | all | history | kept | — |  |
| `unlock` | all | shared | kept | — |  |
| `withdraw_restore` | all | history | dropped | — | as answer_restore |

### M3 · composes: text (21)

| Method | Apps | Effect | Becomes | Rules | Note |
| ------ | ---- | ------ | ------- | ----- | ---- |
| `accept_proposal` | composes | command | changed | D3010 |  |
| `add_paragraph_after` | composes | command | changed | D3008, D3010 | its answer gives an offset |
| `add_paragraphs` | composes | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink |
| `hold` | composes | shared | changed | D3008 | `offset` becomes a text anchor; `words`, how many words on each side, stays a count |
| `look` | composes | view | changed | D3008 | `offset` becomes a text anchor; `words`, how many words on each side, stays a count |
| `move_section` | composes | command | changed | D3010 |  |
| `outline` | composes | read | kept | — |  |
| `page` | composes | view | kept | — |  |
| `paragraphs` | composes | view | kept | — |  |
| `proposals` | composes | view | kept | — |  |
| `propose` | composes | command | changed | D3008, D3010 | positions: `end`, `start` |
| `propose_words` | composes | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink |
| `read_paragraphs` | composes | read | changed | D3008 | positions: `count`; the window never calls it: keep for the AI, merge or drop in the rethink |
| `reject_proposal` | composes | command | changed | D3010 |  |
| `replace_text` | composes | command | changed | D3008, D3010 | positions: `end`, `start` |
| `replace_words` | composes | command | changed | D3008, D3010 | its answer gives an offset; the window never calls it: keep for the AI, merge or drop in the rethink |
| `sections` | composes | read | kept | — | the window never calls it: keep for the AI, merge or drop in the rethink |
| `set_page` | composes | print | changed | D3010 |  |
| `set_paragraph_language` | composes | command | changed | D3010 |  |
| `set_style` | composes | command | changed | D3010 |  |
| `set_words_language` | composes | command | changed | D3010 |  |

### M4 · Styles, palette, language, structure, tables, bibliography, names (65)

| Method | Apps | Effect | Becomes | Rules | Note |
| ------ | ---- | ------ | ------- | ----- | ---- |
| `add_bibliography_entry` | composes | command | changed | D3010 |  |
| `add_table` | composes | command | changed | D3008, D3010 | positions: `cols`, `offset`, `rows` |
| `apply_style` | all | command | changed | D3010 |  |
| `bibliography` | composes | view | kept | — |  |
| `change_scheme` | composes, creates | command | changed | D3010 |  |
| `change_style` | all | command | changed | D3010 |  |
| `check_css` | all | read | kept | — |  |
| `contents` | composes, creates | read | kept | — |  |
| `continue_list` | composes, creates | command | changed | D3010 |  |
| `delete_columns` | composes | command | changed | D3010 |  |
| `delete_rows` | composes | command | changed | D3010 |  |
| `delete_style` | all | command | changed | D3010 |  |
| `deviate` | all | command | changed | D3010 |  |
| `deviate_object_style` | all | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink |
| `deviate_style` | composes | command | changed | D3010 |  |
| `fields` | composes, creates | read | kept | — |  |
| `free_name` | all | read | kept | — |  |
| `hide_style` | all | command | changed | D3010 |  |
| `indent_item` | composes, creates | command | changed | D3010 |  |
| `insert_citation` | composes | command | changed | D3008, D3010 | positions: `offset` |
| `insert_columns` | composes | command | changed | D3008, D3010 | positions: `count` |
| `insert_contents` | composes | command | changed | D3010 |  |
| `insert_reference` | composes, creates | command | changed | D3008, D3010 | positions: `offset` |
| `insert_rows` | composes | command | changed | D3008, D3010 | positions: `count` |
| `language` | all | view | kept | — |  |
| `list_start` | composes, creates | command | changed | D3008, D3010 | positions: `start` |
| `lists` | composes, creates | read | kept | — |  |
| `make_list` | composes, creates | command | changed | D3010 |  |
| `merge_cells` | composes | command | changed | D3008, D3010 | positions: `cols`, `rows` |
| `move_columns` | composes | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink |
| `move_rows` | composes | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink |
| `name_and_describe` | all | command | changed | D3010 |  |
| `name_thing` | all | command | changed | D3010 |  |
| `name_unnamed` | all | command | changed | D3010 |  |
| `new_scheme` | composes, creates | command | changed | D3010 |  |
| `number_headings` | composes, creates | command | changed | D3010 |  |
| `palette` | all | view | kept | — |  |
| `reference_targets` | composes, creates | read | kept | — |  |
| `remove_contents` | composes | command | changed | D3010 |  |
| `remove_scheme` | composes, creates | command | changed | D3010 |  |
| `remove_table` | composes | command | changed | D3010 |  |
| `rename_bibliography_entry` | composes | command | changed | D3010 |  |
| `rename_style` | all | command | changed | D3010 |  |
| `rename_thing` | all | command | changed | D3010 |  |
| `replace_palette` | all | command | changed | D3010 |  |
| `reset_scheme` | composes, creates | command | changed | D3010 |  |
| `set_column` | composes | command | changed | D3010 |  |
| `set_contents` | composes, creates | command | changed | D3010 |  |
| `set_entries` | composes | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink |
| `set_field` | composes, creates | command | changed | D3008, D3010 | positions: `index` |
| `set_heading_level` | all | command | changed | D3010 |  |
| `set_language` | all | print | changed | D3010 |  |
| `set_object_style` | all | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink |
| `set_paragraph_style` | all | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink |
| `set_role` | all | command | changed | D3010 |  |
| `set_style_numbering` | all | command | changed | D3010 |  |
| `set_table_options` | composes | command | changed | D3010 |  |
| `sort_rows` | composes | command | changed | D3010 |  |
| `split_cell` | composes | command | changed | D3008, D3010 | `row` and `col` |
| `style_deletion` | all | read | kept | — |  |
| `style_model` | all | view | kept | — |  |
| `style_uses` | all | view | kept | — |  |
| `styles` | all | view | kept | — |  |
| `tables` | composes | read | kept | — |  |
| `thing_details` | all | read | kept | — |  |

### M5 · Objects layer, shapes, pictures, containers (36)

| Method | Apps | Effect | Becomes | Rules | Note |
| ------ | ---- | ------ | ------- | ----- | ---- |
| `add_container` | all | command | changed | D3008, D3009, D3010 | positions: `col`, `offset`, `row` |
| `add_image` | all | command | changed | D3008, D3009, D3010 | positions: `col`, `offset`, `row` |
| `add_object` | all | command | changed | D3008, D3009, D3010 | positions: `offset` |
| `align_objects` | all | command | changed | D3010 |  |
| `container_types` | all | view | kept | — |  |
| `containers` | all | view | kept | — |  |
| `describe_object` | all | command | changed | D3010 |  |
| `distribute_objects` | all | command | changed | D3010 |  |
| `dock_objects` | all | command | changed | D3010 |  |
| `drop_object` | all | command | changed | D3010 |  |
| `fill_objects` | all | command | changed | D3010 |  |
| `group_objects` | all | command | changed | D3010 |  |
| `images` | all | view | kept | — |  |
| `move_object` | all | command | changed | D3008, D3009, D3010 | positions: `col`, `offset`, `row` |
| `move_objects` | all | command | changed | D3010 |  |
| `objects` | composes, computes | view | changed | D3008, D3009 | its answer anchors objects at row and column numbers |
| `paste_objects` | all | command | changed | D3010 |  |
| `remove_object` | all | command | changed | D3009, D3010 |  |
| `remove_objects` | all | command | changed | D3010 |  |
| `reorder_objects` | all | command | changed | D3010 |  |
| `resize_object` | all | command | changed | D3008, D3009, D3010 | positions: `col`, `row` |
| `restack_object` | all | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink; overlaps `restack_objects` |
| `restack_objects` | all | command | changed | D3010 | overlaps `restack_object` |
| `rotate_object` | all | command | changed | D3009, D3010 |  |
| `set_container_source` | all | command | changed | D3010 |  |
| `set_text` | all | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink; overlaps `write_words` |
| `set_wrap` | composes | command | changed | D3010 |  |
| `shapes` | all | view | kept | — |  |
| `size_objects` | all | command | changed | D3010 |  |
| `slide` | computes, creates | view | changed | D3009 |  |
| `stack_objects` | all | command | changed | D3010 |  |
| `stretch_objects` | all | command | changed | D3010 |  |
| `swap_objects` | all | command | changed | D3010 |  |
| `take_out_object` | all | command | changed | D3010 |  |
| `ungroup_object` | all | command | changed | D3010 |  |
| `write_words` | all | command | changed | D3009, D3010 | overlaps `set_text` |

### M6 · creates: slides, layouts, templates (26)

| Method | Apps | Effect | Becomes | Rules | Note |
| ------ | ---- | ------ | ------- | ----- | ---- |
| `add_placeholder` | creates | command | changed | D3010 |  |
| `add_slide` | creates | command | changed | D3010 |  |
| `change_template` | creates | command | changed | D3010 |  |
| `change_theme` | creates | command | changed | D3010 |  |
| `describe_layout` | creates | command | changed | D3010 |  |
| `insert_agenda` | creates | command | changed | D3010 |  |
| `layout` | creates | read | kept | — |  |
| `layouts` | creates | read | kept | — |  |
| `mark_placeholder` | creates | command | changed | D3010 |  |
| `move_slide` | creates | command | changed | D3008, D3010 | positions: `at` |
| `name_layout` | creates | command | changed | D3010 |  |
| `new_layout` | creates | command | changed | D3010 |  |
| `put_picture` | creates | command | changed | D3010 |  |
| `remove_slide` | creates | command | changed | D3010 |  |
| `save_as_template` | creates | read | kept | — |  |
| `set_print_setup` | creates | print | changed | D3010 |  |
| `set_slide_layout` | creates | command | changed | D3010 |  |
| `set_slide_notes` | creates | command | changed | D3010 |  |
| `set_slide_time` | creates | command | changed | D3010 |  |
| `set_snap` | creates | command | changed | D3010 |  |
| `slides` | creates | view | kept | — |  |
| `template` | creates | read | kept | — |  |
| `template_change_preview` | creates | read | kept | — |  |
| `unmark_placeholder` | creates | command | changed | D3010 |  |
| `update_layout_instead` | creates | command | changed | D3010 |  |
| `update_layout_preview` | creates | read | kept | — |  |

### M7 · computes: cells, formulas, names, charts, pivots, SQL (47)

| Method | Apps | Effect | Becomes | Rules | Note |
| ------ | ---- | ------ | ------- | ----- | ---- |
| `add_sheet` | computes | command | changed | D3010 |  |
| `apply_named_style` | computes | command | changed | D3008, D3010 | positions: `col`, `row` |
| `cell_style_at` | computes | view | changed | D3008 | positions: `col`, `row`; the window never calls it: keep for the AI, merge or drop in the rethink |
| `cell_styles` | computes | view | changed | D3008 | a viewport read: may still ask by row and column number (D3008); its answer carries row and column ids |
| `cells` | computes | view | changed | D3008 | a viewport read: may still ask by row and column number (D3008); its answer carries row and column ids |
| `chart_figure` | computes | view | kept | — |  |
| `chart_kinds` | computes | read | kept | — |  |
| `charts` | computes | view | kept | — |  |
| `clear_cell_style` | computes | command | changed | D3010 |  |
| `define_chart` | computes | command | changed | D3010 | the window never calls it: keep for the AI, merge or drop in the rethink |
| `define_name` | computes | command | changed | D3008, D3010 | `range` and `anchor` are row and column numbers |
| `define_pivot` | computes | command | changed | D3008, D3010 | positions: `col`, `row` |
| `define_sql` | computes | command | changed | D3008, D3010 | positions: `col`, `row` |
| `delete_pivot` | computes | command | changed | D3010 |  |
| `forget_chart` | computes | command | changed | D3010 |  |
| `function_help` | computes | read | kept | — |  |
| `functions` | computes | read | kept | — |  |
| `insert_chart` | computes | command | changed | D3008, D3010 | `place` takes row and column numbers |
| `move_to_sheet` | computes | command | changed | D3010 |  |
| `move_to_slide` | computes | command | changed | D3010 |  |
| `name_and_describe_range` | computes | command | changed | D3010 |  |
| `names` | computes | view | kept | — |  |
| `number_formats` | computes | view | kept | — |  |
| `outcome_table` | computes | view | changed | D3008 | positions: `col`, `row` |
| `pivot_sql` | computes | read | kept | — |  |
| `pivot_to_sql` | computes | command | changed | D3010 |  |
| `pivots` | computes | read | kept | — |  |
| `preview_figure` | computes | read | kept | — |  |
| `print_setup` | computes, creates | view | changed | D3009 |  |
| `random_preview` | computes | read | kept | — |  |
| `random_state` | computes | view | kept | — |  |
| `remove_name` | computes | command | changed | D3010 |  |
| `rename_name` | computes | command | changed | D3010 |  |
| `resample` | computes | command | changed | D3010 |  |
| `resize_lines` | computes | command | changed | D3008, D3010 | `sizes` are by row or column index |
| `set_cells` | computes | command | changed | D3008, D3010 | cells by row and column |
| `set_print_page` | computes | print | changed | D3010 |  |
| `set_random_seed` | computes | command | changed | D3010 |  |
| `set_sheet_print` | computes | print | changed | D3010 |  |
| `sheets` | computes | view | kept | — |  |
| `sizes` | computes | view | changed | D3008 | its answer lists rows and columns by index |
| `sql_preview` | computes | read | kept | — |  |
| `structure` | computes | command | changed | D3008, D3010 | positions: `at`, `count` |
| `tabs` | computes | view | kept | — |  |
| `trace` | computes | read | changed | D3008 | positions: `col`, `row` |
| `update_chart` | computes | command | changed | D3010 |  |
| `update_pivot` | computes | command | changed | D3010 |  |

### M8 · Cross-cutting: search, writing tools, fonts, scrapbook, replay, what-if, AI consent, help (43)

| Method | Apps | Effect | Becomes | Rules | Note |
| ------ | ---- | ------ | ------- | ----- | ---- |
| `add_font` | all | command | changed | D3010 |  |
| `add_font_to_server` | all | command | changed | D3010 |  |
| `ai_consent` | all | read | kept | — |  |
| `as_of` | all | read | kept | — |  |
| `as_planned` | all | read | kept | — |  |
| `as_what_if` | all | read | kept | — | the window never calls it: keep for the AI, merge or drop in the rethink |
| `check_font_file` | all | read | kept | — |  |
| `font_file` | all | read | kept | — |  |
| `fonts_in_document` | all | read | kept | — |  |
| `get_fonts` | all | command | changed | D3010 |  |
| `glasses` | composes | read | kept | — |  |
| `glasses_wear` | composes | private | changed | D3008 | dismissed glosses and answers use offsets |
| `gloss_alternatives` | composes | read | changed | D3008 | positions: `end`, `start` |
| `gloss_dismiss` | composes | private | changed | D3008 | positions: `end`, `start` |
| `help_search` | all | read | kept | — |  |
| `help_topic` | all | read | kept | — |  |
| `keep_server_fonts` | all | command | changed | D3010 |  |
| `replace_font` | all | command | changed | D3010 |  |
| `scrapbook` | all | read | kept | — |  |
| `scrapbook_add_image` | all | private | kept | — |  |
| `scrapbook_edit` | all | private | kept | — |  |
| `scrapbook_export` | all | read | kept | — |  |
| `scrapbook_file` | all | read | kept | — |  |
| `scrapbook_image` | all | read | kept | — |  |
| `scrapbook_jot` | all | private | kept | — |  |
| `scrapbook_make_folder` | all | private | kept | — |  |
| `scrapbook_mark_shared` | all | private | kept | — |  |
| `scrapbook_pin` | all | private | kept | — |  |
| `scrapbook_remove` | all | private | kept | — |  |
| `scrapbook_remove_folder` | all | private | kept | — |  |
| `scrapbook_rename_folder` | all | private | kept | — |  |
| `scrapbook_unpin` | all | private | kept | — |  |
| `search_find` | all | read | changed | D3008, D3009 | its answer places hits by position |
| `search_preview` | all | read | changed | D3008, D3009 | its answer names cells by row and column |
| `search_replace` | all | command | changed | D3009, D3010 |  |
| `set_ai_consent` | all | shared | kept | — |  |
| `thing_last_seen` | all | read | kept | — |  |
| `use_this_version` | all | command | changed | D3010 |  |
| `what_if_apply` | all | private | kept | — | the window never calls it: keep for the AI, merge or drop in the rethink |
| `what_if_changes` | all | read | kept | — | the window never calls it: keep for the AI, merge or drop in the rethink |
| `what_if_commit` | all | command | kept | — | the window never calls it: keep for the AI, merge or drop in the rethink |
| `what_if_drop` | all | private | kept | — | the window never calls it: keep for the AI, merge or drop in the rethink |
| `what_if_start` | all | private | changed | D3008 | its answer carries `base`; the window never calls it: keep for the AI, merge or drop in the rethink |

### M9 · People, keys, redaction, peers (with the cryptography) (15)

| Method | Apps | Effect | Becomes | Rules | Note |
| ------ | ---- | ------ | ------- | ----- | ---- |
| `accept_owner` | all | people | kept | — |  |
| `add_user` | all | people | changed | D3195 | invites with a one-time code (Taiga #1214); typed with M2, as is `new_code`, which is new |
| `audit_log` | all | read | kept | — |  |
| `change_password` | all | people | kept | — |  |
| `change_role` | all | people | kept | — |  |
| `delete_document` | all | people | kept | — |  |
| `leave` | all | people | kept | — |  |
| `new_recovery_key` | all | people | kept | — |  |
| `propose_owner` | all | people | kept | — |  |
| `redact` | all | history | kept | — |  |
| `redaction_plan` | all | read | kept | — |  |
| `remove_person` | all | people | kept | — |  |
| `set_details` | all | people | kept | — |  |
| `set_signing_key` | all | people | dropped | — | device keys certified by the person key (cryptography paper, decisions 9-11) |
| `users` | all | read | kept | — | the window never calls it: keep for the AI, merge or drop in the rethink |

### M10 · Import, export, printing (6)

| Method | Apps | Effect | Becomes | Rules | Note |
| ------ | ---- | ------ | ------- | ----- | ---- |
| `download_claudia` | all | read | kept | — |  |
| `export_choices` | composes | read | kept | — |  |
| `export_claudia` | all | read | kept | — |  |
| `export_content` | all | read | kept | — |  |
| `export_office` | all | read | changed | D3256 | typed with M2; `cancel_export` is new |
| `report_output` | all | read | kept | — |  |

The 63 HTTP routes of protocol 3 are not part of protocol 4: the 44 `/api/admin/*` routes belong to the administration of a shared server (M11), the others to the documents' list and files, which M2 and M9 take up with the peer-to-peer design.

## Part 3: the methods of M2 and M3, typed

Types are written in TypeScript's notation, which is what the web gets generated (the Rust types say the same in
Rust). `T | null` may be null; `field?:` may be left out. Times are ISO 8601 in UTC and for people only: nothing is
ordered by them (P2P design, decision 6).

### 3a · Shared types

```ts
// Ids (D3007): opaque strings, compared only for equality.
type ParagraphId = CharId   // the paragraph break that begins the paragraph is a character too (P2P design, decision 9); CharId: 3e
type ObjectId = string; type SlideId = string; type SheetId = string; type TableId = string; type StyleId = string
type RowId = string; type ColumnId = string            // of a sheet or of a table
type StepId = string        // one step of the history: device id and counter (P2P design, decision 5)
type BranchId = string      // a line of the history: the main one, an offline branch, a restore, a removal
type CheckpointId = string
type Version = string       // the state a replica has reached (a version vector, D3010)
type ConnectionId = number  // one window's connection to the core, for presence and joined/left

type User = string          // a name in the document's list of people
type Role = 'owner' | 'editor' | 'viewer'

// Where (D3008; the character range is D3136's)
type CharRange = { from: CharId; to: CharId }                               // both ends inclusive
type Cells = { sheet: SheetId; rows: [RowId, RowId]; columns: [ColumnId, ColumnId] }

// What presence shows and a lock holds: the parts of P2P design, decision 23
type Region =
  | { text: CharRange }                                   // a lock widens it to n words on each side (D11)
  | { block: { from: ParagraphId; to: ParagraphId } }     // whole paragraphs, before a move
  | { objects: ObjectId[] }
  | { cells: Cells }
  | { table: { table: TableId; rows?: RowId[]; columns?: ColumnId[] } }
  | { slide: SlideId }                                    // before its removal
  | { sheet: SheetId }                                    // before its removal
  | { style: StyleId }                                    // while its dialog or CSS editor is open

type Person = { id: ConnectionId; user: User; color: string }
type Presence = { user: User; regions: Region[]; locked: boolean }
type UndoState = { can_undo: boolean; can_redo: boolean; undo_label: string; redo_label: string }
type Checkpoint = { id: CheckpointId; label: string; author: User | null; marks: Version; time: string }
type StepWords = { text: string; cut: boolean }              // at most 40 characters, and whether there were more
type StepDescription =                                       // what a step did; the window says it in its language (D3109)
  | { kind: 'created' } | { kind: 'typed'; words: StepWords } | { kind: 'deleted'; words: StepWords }
  | { kind: 'replaced'; deleted: StepWords; typed: StepWords }
  | { kind: 'new_paragraph' } | { kind: 'joined_paragraphs' } | { kind: 'merged' }
  | { kind: 'changed_page' } | { kind: 'other' }
type LogEntry = {
  step: StepId; author: User | null; origin: 'do' | 'undo' | 'redo'; time: string
  description: StepDescription; of: StepId | null; redacted: boolean   // author null: a name not known here (D3130)
  original?: { when: string; who: User | null; what: string; said: boolean }[]   // an import of an owner's export
}
type Branch = {
  id: BranchId; kind: 'main' | 'offline' | 'restore' | 'removal'; label: string
  active: boolean                    // the line this window works on
  forked_from: StepId | null; head: StepId | null   // null: none, or not known here (the other's branch, Q7)
}
type ChatMessage = {
  number: number; author: User; to: User | 'all'; text: string; time: string; at: StepId | null
  redacted?: boolean
  via?: { provider: string; label: string; remote: boolean; note: string }   // who answered for the ai (E7.11)
}
```

### 3b · The handshake

```ts
// hello: the first frame, as in protocol 3; credentials change with the cryptography (M9)
type Hello = {
  protocol: 4; user: User; password: string; one_time_code?: string   // with a code, the password is the one they choose (D3195)
  create?: boolean; locale?: string
  recovery_key?: string; access?: string
  import?: string                                        // with create: the file it is made of (D3255), as below
}
type Welcome = {
  protocol: 4; supported: number[]                       // D3006
  user: User; role: Role; doc: string; app: 'composes' | 'computes' | 'creates'
  branch: BranchId; version: Version                     // was line and revision (D3010)
  id: ConnectionId; color: string; locale: string
  people: Person[]; presence: Presence[]; checkpoints: Checkpoint[]   // people: other windows, other devices' too (D3178)
  limits: { max_text: number }
  created: boolean                                       // this hello made the document: show the recovery key
  connected: boolean                                     // a connection of the document caught up (D3164); the first P2P cut
  apart: boolean                                         // the device counts itself apart: the "Not connected" bar (D3129)
}
```

A hello's `user` and `password` open the document for that user, and nobody else (D3206): `unauthorized` says that they are
not right, never which of them, and the window closes with 4401. A hello that creates makes `user` the owner.

`import` names a file that was read before, over HTTP (D3254). It is used up once the document was made, so that a hello refused
for its password can be sent again; `import_gone` says that it is not held any more.

```ts
// POST /api/imports: the file is the body, its name the header x-claudia-name, percent-encoded. One JSON object on each line.
type FileToImport = {                                    // 200, the first line; the file is held while the answer is open
  import: string; name: string; format: 'docx' | 'odt'; app: 'composes' | 'computes' | 'creates'; size: number
  suggested_name: string
  losses: Loss[]
}
type ImportEnded = { ended: 'used' | 'expired' | 'replaced' | 'stopping' }   // the last line, unless the page went first
type ImportRefused = {                                   // 400, 413 or 422, the whole answer
  error: 'bad_request' | 'not_this_format' | 'unknown_kind' | 'password_protected' | 'damaged' | 'too_large'
       | 'file_too_large' | 'took_too_long' | 'single_xml_file'
  named_as?: 'docx' | 'odt'; looks_like?: 'picture' | 'spreadsheet' | 'presentation'; most_bytes?: number
  save_as?: 'docx' | 'odt'                               // with single_xml_file: saved in it, the file would be imported (D3286)
}
```

An export (D3256) is asked for on the window's socket and answered once the file is made, later than requests that came after it. The
file is then fetched over HTTP, for as long as the window holds it.

```ts
// Methods
export_office({ format: 'docx' | 'odt' }): FileToSave    // read; takes the document as the window shows it now (D3258)
cancel_export({}): {}                                    // private; stops what is made, forgets what is held
type FileToSave = { export: string; format: 'docx' | 'odt'; size: number; losses: Loss[] }
type Loss = { kind: LossKind; effect: 'gone' | 'changed'; count: number; details: string[] }   // the codes of D3252

// POST /api/exports: 200 with the file, as often as asked for; 404 once it isn't held any more
type FetchFile = { export: string }
```

An answer that failed carries an error (D3005): the codes of protocol 3 stay, but `stale` (D3012), and
`not_in_this_build` is new (D3128), for a method of the table above that this build of the core does not serve yet.
The error is open: a client reads the fields it knows and passes over the rest.

```ts
type ErrorCode =
  | 'bad_request' | 'unknown_method' | 'not_in_this_build' | 'command_error' | 'forbidden' | 'unauthorized'
  | 'not_found'                      // also a character not here, such as a provisional id the core cannot resolve (D3120)
  | 'unavailable' | 'sealed' | 'locked' | 'conflict' | 'too_many_tries' | 'too_many' | 'internal' | 'busy'
  | 'unsupported_protocol' | 'not_saved' | 'restarted' | 'held'
  | 'signed_in_as_another'           // somebody else opened the document on this device since the core started (D3206)
  | 'weak_password'                  // to a hello that creates, or that brings a one-time code
  | 'code_wrong' | 'code_used' | 'code_replaced'             // to a hello with a one-time code (D3195)
  | 'name_taken'                     // to `add_user`: somebody is called so, or invited
  | 'made_by_older_version'
  | 'made_by_newer_version'          // the document is of a kind this version doesn't know (D3277)
  | 'waits_for_keys'                 // to an edit: new keys come first, from an owner's or editor's claudia (D3276)
  | 'import_gone'                    // to a hello with import (D3255)
  | 'export_failed' | 'export_cancelled'                     // to `export_office` (D3256)
  | 'paper_size' | 'no_room'         // to `set_page` (D3288)
type ProtocolError = {
  code: ErrorCode; message: string
  held_by?: User                     // with locked: who holds it, the author's name for their own other window;
                                     // left out where the holder cannot be named here (D3177)
  own_window?: boolean               // with locked: the device's author holds it in another window (D3177)
  signed_in?: User                   // with signed_in_as_another: who
  retry_after?: number               // with too_many_tries: whole seconds
}
```

### 3c · The methods of M2

19 methods; the 8 of the restore consensus and `changes_since` are dropped (part 2). "As in 3" means the parameters
of protocol 3 stay.

| Method | Parameters | Answer | Change beyond the rules |
| ------ | ---------- | ------ | ----------------------- |
| `ping` | — | `{ version: Version; branch: BranchId }` | |
| `set_locale` | `{ locale: string }` | `{ locale: string }`, as understood | |
| `snapshot` | — | `{ version; branch; app; state_schema: number; state: AppState }` | `AppState` is each app's, typed with its milestone (composes: with M3, below). It ends nobody's typing: what the window types is in it under its provisional ids (D3289) |
| `branches` | — | `Branch[]` | `kind` and `label` are new: offline work, restores and removals that crossed an edit are branches (P2P design, decisions 13, 14, 20) |
| `peek_branch` | `{ branch: BranchId }` | `snapshot`'s answer, with `branch` | |
| `peek_revision` | `{ step: StepId; state?: boolean }` | `{ step; entry: LogEntry; focus: Region[]; app; state_schema?; state? }` | a step is named by its id, not by `"main:12"`; the name of the method stays |
| `log` | `{ limit?: number }` (1–5000, 200) | `LogEntry[]`, oldest first | each entry names its `step`, not a revision; the steps the author's branch shows, in the order they came to be shown (D3119) |
| `chat` | `{ text: string; ai_mode?: 'act' \| 'propose' }` | `ChatMessage` | |
| `chat_log` | `{ limit?: number }` | `ChatMessage[]`, oldest first | |
| `checkpoints` | — | `Checkpoint[]`, oldest first | a checkpoint has an `id`, not a number: two replicas can save one at the same time |
| `save_checkpoint` | `{ label?: string }` | `{ saved: boolean; checkpoint: Checkpoint \| null }` | |
| `discard_side_history` | — | `{ discarded: BranchId[] }` | removes branches nobody works on, not revisions |
| `history` | — | `UndoState` | |
| `undo` | — | `{ applied: boolean; version: Version \| null; waiting: boolean }` | `waiting` (D3012) |
| `redo` | — | as `undo` | |
| `presence` | `{ regions: Region[] }` | `{}` | |
| `lock` | `{ regions: Region[] }` | `{}` | the regions are those of P2P design, decision 23 |
| `unlock` | — | `{}` | |
| `roster` | — | `{ user: User; role: Role; state: RosterState }[]` | the users, the first owner first, then who is invited (D3195, D3197) |
| `add_user` | `{ user: User; role: 'editor' \| 'viewer' }` | `{ code: string }` | owners only, `forbidden` otherwise; `name_taken`. The code is told this once: the device keeps it nowhere (Taiga #1214) |
| `new_code` | `{ user: User }` | `{ code: string }` | for somebody invited who is no user yet, `not_found` otherwise; the older codes stop working (D3195) |

### 3d · The events of M2

```ts
type CommandEvent = {                // a step was applied, by anyone; viewers get step and version only
  step: StepId; version: Version; cause?: number | string   // the request's id, for its own connection (D3011)
  author?: User | null; origin?: 'do' | 'undo' | 'redo'; time?: string; description?: StepDescription
}
type HistoryEvent = UndoState & { author: User | null }      // to that author only
type CheckpointEvent = Checkpoint
type ChatEvent = ChatMessage                                 // a private one only to its sender and recipient
type JoinedEvent = Person                                    // also a window of another device on this branch (D3178)
type LeftEvent = { id: ConnectionId; user: User }
type SwitchedEvent = { user: User; from: BranchId; to: BranchId }   // to every window; the one that switched snapshots again
type RebuiltEvent = {}                                       // the state was rebuilt (a redaction): snapshot again
type WaitingEvent = { step: StepId; region: Region | null; held_by: User | null }   // own step held back by a lock
                                                             // (D3012); null: not known here yet (D3130)
type ReleasedEvent = { step: StepId }                        // it was let through, after the release
type OfflineBranchEvent = { branch: Branch }                 // work done offline is offered for merging (D3012); after
                                                             // both wrote apart: the other's branch, their name as its label (Q7)
type ConnectedEvent = { connected: boolean; apart: boolean } // the indicator (D3164) and the bar (D3129), never both true
type OtherWaitedEvent = { step: StepId; user: User | null }  // the winner of a lock race: the other's step waited
                                                             // behind their words; null: "another device"
type RosterChangedEvent = {}                                 // ask for `roster` anew, and for `log`, as what somebody wrote who
                                                             // is out has no line any more (D3197)
type OutEvent = { why: 'code_used_twice' | 'code_used_by_another' | 'code_replaced' }   // the person is out: what is shown stays,
                                                             // to be copied, and no edit is taken (D3195); also the welcome's `out`
type RosterState = 'user' | 'user_code_tried_again' | 'invited' | 'unconfirmed' | 'code_used_twice'
type HeldEvent = { items: HeldWords[] }                      // every stretch someone else holds now, [] for none,
                                                             // sent when it changed (D3107); never one's own lock (D3120)
type HeldWords = {                   // the held characters: `after`, then everything to the end of `char_range`
  id: string                         // as the preview of what is typed there names it: "~k" for this device's session k
  user: User | null                  // the holder's name; null: not known here, "another device" (D3130)
  own_window: boolean                // "her in another window": this device's author, user her name
  after: CharId | null; char_range: CharRange | null       // as a Preview places them
}
type PeopleEvent = { items: WindowPlace[] }                  // every other window that shows a caret or a selection,
                                                             // [] for none, sent when it changed (D3107)
type WindowPlace = {
  id: string                         // its connection's id, in decimal
  user: User | null                  // whose; null: not known here (D3130)
  own_window: boolean                // another window of this device's author; user is her name
  caret: { after: CharId | null } | null   // after: null at the start of the text; null: not shown
  selection: CharRange | null        // real ids only (D3120): a caret in held words is placed by the preview
}
type EphemeralEvent =                                        // not stored
  | { kind: 'presence'; sender: User; data: { regions: Region[]; locked: boolean } }   // peers, until #1061
  | { kind: 'typing'; sender: User; data: { on: boolean } }    // the ai is writing, or stopped
  | { kind: 'person_left' | 'person_removed'; sender: User; data: { user: User } }
  | { kind: 'owner_changed'; sender: User; data: { owner: User } }
  | { kind: 'role_changed'; sender: User; data: { user: User; role: Role } }
  | { kind: 'server_fonts_changed' | 'document_deleted'; sender: User; data: {} }
```

`branch` of protocol 3 (the document moved to another line for everybody) becomes `switched`: a line changes for one
person, when she switches (P2P design, decision 20). Every window of the document hears it, so that a client may show
who works where; only the window that switched has to snapshot again. `restore_proposed` and `restore_resolved` are dropped with
the restore consensus; `redacted` comes with M9, `thing_renamed` with M4, `stale` (functions changed) with M7.

### Answers on M2 (the owner, 2026-12-15)

1. Checkpoints have ids on the wire; the number people see is derived in order.
2. A client sends the stretch it is on; the core widens a text lock to n words on each side.
3. Whether other windows need to hear a switch is open, so `switched` goes to every window with the `user` who
   switched.

### 3e · The text of composes (M3)

```ts
// A character's id is its id series and its counter (P2P design, decision 5; D3013, D3135). The series is the
// opening id of its dot, or a lock session's ~k for a provisional id (D3120); a client keeps it opaque
type CharId = [series: string, counter: number]
type TextChunk = {                   // consecutive visible characters of one opening, with consecutive counters
  series: string; start: number       // the first character is [series, start], the next [series, start + 1], ...
                                      // counted in Unicode scalar values (D3123): an emoji is one character
  text: string                        // a paragraph break is not in it: it begins a TextParagraph
  author: User | null; via: User | null; language?: string | null   // via: whom the ai wrote it for
}
type TextParagraph = {
  id: ParagraphId; style: StyleId; chunks: TextChunk[]   // the visible characters, in order; no tombstones
  language?: string | null                           // its own; none or null: the document's
  name?: string; description?: string
  item?: ListItem | null; label?: Label; generated?: Toc | null; entries?: ContentsEntry[]
  fields?: Field[]; shown?: Shown[]                  // these six as in protocol 3, typed with M4
}
type ParagraphSummary = { id: ParagraphId; index: number; style: StyleId; text: string; label?: Label; name?: string }
type Proposal = {
  id: string; author: User; char_range: CharRange; original: string; replacement: string | null   // null: a remark
  reason: string; state: 'open' | 'accepted' | 'rejected' | 'dismissed' | 'withdrawn'; outdated: boolean
}
type PageSetup = {                   // lengths in mpt, thousandths of a point (D904); the paper has no name (D3287)
  width: number; height: number      // of the paper standing upright: the short side, the long side
  orientation: 'portrait' | 'landscape'
  margins: [top: number, right: number, bottom: number, left: number]; page_numbers: boolean   // of the page as it lies
}
type Done = { version: Version; waiting: boolean }   // what a command answers, unless it says more (D3010, D3012)
type AppState = { app: 'composes'; paragraphs: TextParagraph[]; proposals: Proposal[]; page: PageSetup; ... }
                                     // the rest of composes' state is typed with M4 and M5
```

### 3f · The methods of M3

| Method | Parameters | Answer | Change beyond the rules |
| ------ | ---------- | ------ | ----------------------- |
| `paragraphs` | — | `{ version; styles; lists; schemes; paragraphs: TextParagraph[] }` | text chunks carry ids; styles, lists, schemes as in 3, typed with M4 |
| `proposals` | — | `Proposal[]`, the open ones | a proposal covers a `char_range` |
| `replace_text` | `{ after: CharId \| null; remove?: CharRange; text: string }` | `Done & { cursor: CharId \| null }` | remove the characters of `remove` (its paragraph breaks too: paragraphs join), then put `text` after `after`, or at the head of the text for null (D3122); a line break makes a paragraph; `cursor` is the last character put in, or `after`; ids may be provisional (D3120), and one the core cannot resolve is `not_found` |
| `replace_words` | `{ paragraph: ParagraphId; find: string; text: string; occurrence?: number }` | `Done & { cursor: CharId \| null }` | `occurrence` counts appearances, it is no position; its `cursor` is never null |
| `add_paragraph_after` | `{ paragraph: ParagraphId }` | `Done & { paragraph: ParagraphId }` | no offset in the answer |
| `add_paragraphs` | `{ after: ParagraphId \| null; text: string; style?: StyleId }` | `Done & { paragraphs: ParagraphId[] }` | |
| `move_section` | `{ heading: ParagraphId; before: ParagraphId \| null }` | `Done` | takes the block lock first (P2P design, decision 23) |
| `set_style` | `{ paragraph: ParagraphId; style: StyleId }` | `Done` | |
| `set_paragraph_language` | `{ paragraphs: ParagraphId[]; language: string \| null }` | `Done` | |
| `set_words_language` | `{ char_ranges: CharRange[]; language: string \| null }` | `Done` | a mark from character to character (P2P design, decision 17) |
| `propose` | `{ char_range: CharRange; reason: string; replacement?: string }` | `Done & { proposal: string }` | the ai only, as in 3 |
| `propose_words` | `{ paragraph: ParagraphId; find: string; occurrence?: number; reason: string; replacement?: string }` | `Done & { proposal: string }` | |
| `accept_proposal` | `{ id: string }` | `Done` | |
| `reject_proposal` | `{ id: string }` | `Done` | |
| `look` | `{ at: CharId; words?: number }` (0–max, 3) | `{}` | the caret is after `at`; `words` stays a count |
| `hold` | as `look` | `{}` | a text lock (D11; M2 answer 2) |
| `read_paragraphs` | `{ first?: ParagraphId; count?: number; containing?: string }` | `{ version; total; paragraphs: ParagraphSummary[]; more: ParagraphId \| null }` | |
| `outline` | — | `{ version; total; headings: ParagraphSummary[] }` | |
| `sections` | — | `{ version; sections: { heading: ParagraphId; level: number; last: ParagraphId; paragraphs: number }[] }` | |
| `page` | — | `PageSetup` | main's, for everybody (D3287); ends nobody's typing (D3289) |
| `set_page` | `{ setup: PageSetup }` | `Done` | the sides in either order; `paper_size` or `no_room` for a page that can't be printed (D3288); the window's own typing ends first (D3304). The page it is already makes no step |

`index` in `ParagraphSummary` and `paragraphs` in `sections` are numbers in reads, for people and the ai (D3008).

### 3g · The events of M3

Text events are id operations the core has placed (D3011): the client applies them to the text chunks it holds and moves
nothing else, since every anchor stays valid; a provisional id (D3120) is renamed once, by `named`. One `text` event is
one change, by anyone, as its operations in order; the client applies them together, so that a replacement's delete
and insert never show apart (D3127). A change a request of this connection caused carries its `id` as `cause`, once.
A text event carries no version: the client's version changes with the next `command` event or answer, and none comes
while a lock session lives.

```ts
type TextEventBatch = { cause?: number | string; operations: TextEvent[] }   // the data of the event `text` (D3127)
type TextEvent =
  | { op: 'insert'; after: CharId | null; chunk: TextChunk }   // new characters right after a visible one; null: at the head
  | { op: 'paragraph'; after: CharId | null; paragraph: ParagraphId; style: StyleId }   // a paragraph break: a paragraph
                                                           // begins; null: at the head, before the first (D3122, D3073)
  | { op: 'delete'; char_ranges: CharRange[] }             // gone; a paragraph break among them joins two paragraphs
  | { op: 'move'; first: ParagraphId; last: ParagraphId; before: ParagraphId | null }
  | { op: 'style'; paragraph: ParagraphId; style: StyleId }
  | { op: 'languages'; paragraph: ParagraphId; language: string | null; marks: { char_range: CharRange; language: string | null }[] }
type ProposalsEvent = { items: Proposal[] }                // new or changed; replace what is held under their ids
type PageEvent = { setup: PageSetup }
type LanguageEvent = { language: string }                  // the document's language
// While somebody holds words (P2P design, decision 26): every preview of what they type that the window is to show
// now, replacing the set it showed; [] = none (D3120, D3133). Not to the typing window for its own session. At a
// release it comes before the text event with the real characters
type PreviewsEvent = { items: Preview[] }
type Preview = {
  id: string                                               // names it while it lasts; opaque
  user: User | null                                        // who types; null: not known here (D3130)
  own_window: boolean                                      // typed in this device's other window, by its author
  after: CharId | null                                     // the character before the words held; null: the head
  char_range: CharRange | null                             // the words held, real ids only, deleted ones included;
                                                           // null: none, text goes right after `after`
  text: string                                             // what they read now, in place of char_range
  caret: number                                            // characters of text before their caret, in Unicode scalar
}                                                          // values (D3123), not UTF-16 code units: the web converts
// To the typing window only, when its lock session ends: what its provisional ids became (D3120). Ids of the series
// in no entry were typed and deleted again. It comes before the answer or the text event of the change that ended
// the session (D3125)
type NamedEvent = { series: ProvisionalSeries; ids: { from: number; to: CharId; count: number }[] }
type ProvisionalSeries = string                            // ~k, a lock session's id series: a type of its own
```

`split` and `join` of protocol 3 are gone: a paragraph begins with its paragraph break, so they are an insert and a
delete like any other (P2P design, decision 9). The events of lists, labels, fields and tables of contents come with
M4.

### Answers on M3 (the owner, 2026-12-15)

1. A character's id is `[series, counter]`, and a client counts within an id series (D3013, which supersedes D3007 in
   part; the words are D3135's).
2. `replace_text` stays one method: remove a character range, then put text after a character (the words are
   D3136's).
3. `split` and `join` go: a paragraph's break is inserted and deleted like any other character.
