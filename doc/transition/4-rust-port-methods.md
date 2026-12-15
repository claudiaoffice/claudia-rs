# Rust port: method checklist

Every method of claudia protocol 3 (`claudia-protocol-3.json`), grouped by the milestone of the transition plan that builds it. Tick a box when the Rust core answers the method and its conformance tests pass.

Columns: **py** = server test files that call the method · **e2e** = end-to-end test files · **web** = web unit test files. Notes: *ids* = positional parameters to replace by ids; *drop* = not ported; *differs per app* = one name, different parameters per app, to unify.

286 methods: 277 to build, 9 to drop.

| Milestone | To build | Drop |
|---|---|---|
| M2 Server shell, session and history | 19 | 8 |
| M3 composes: text | 21 | 0 |
| M4 Styles, palette, language, structure, tables, bibliography, names | 65 | 0 |
| M5 Objects layer, shapes, pictures, containers | 36 | 0 |
| M6 creates: slides, layouts, templates | 26 | 0 |
| M7 computes: cells, formulas, names, charts, pivots, SQL | 47 | 0 |
| M8 Cross-cutting: search, writing tools, fonts, scrapbook, replay, what-if, AI consent, help | 43 | 0 |
| M9 People, keys, redaction, peers (with the cryptography) | 14 | 1 |
| M10 Import, export, printing | 6 | 0 |

## M2 · Server shell, session and history (27)

| ☐ | Method | Apps | Effect | Notes | py | e2e | web |
|---|---|---|---|---|---|---|---|
| – | `answer_restore` | all | history | drop: no consent among editors any more | 1 | 0 | 1 |
| [ ] | `branches` | all | read |  | 4 | 0 | 3 |
| – | `changes_since` | all | read | drop: replaced by peer sync; check whether a client still needs it | 3 | 0 | 1 |
| [ ] | `chat` | all | shared |  | 33 | 1 | 8 |
| [ ] | `chat_log` | all | read |  | 8 | 0 | 3 |
| [ ] | `checkpoints` | all | view |  | 5 | 0 | 2 |
| [ ] | `discard_side_history` | all | history |  | 1 | 0 | 1 |
| [ ] | `history` | all | read |  | 14 | 1 | 6 |
| [ ] | `lock` | all | shared |  | 8 | 1 | 6 |
| [ ] | `log` | all | view |  | 17 | 3 | 6 |
| [ ] | `peek_branch` | all | read |  | 2 | 0 | 1 |
| [ ] | `peek_revision` | all | read |  | 2 | 0 | 2 |
| [ ] | `ping` | all | read |  | 24 | 0 | 2 |
| [ ] | `presence` | all | read |  | 7 | 0 | 5 |
| – | `propose_restore` | all | history | drop: a restore is a personal branch (peer-to-peer design, decision 20) | 3 | 0 | 2 |
| – | `propose_restore_step` | all | history | drop: as propose_restore | 1 | 0 | 1 |
| – | `propose_switch` | all | history | drop: as propose_restore | 1 | 0 | 1 |
| [ ] | `redo` | all | history |  | 5 | 0 | 1 |
| – | `restore_policy` | all | read | drop: as answer_restore | 2 | 0 | 1 |
| [ ] | `roster` | all | read |  | 2 | 0 | 0 |
| [ ] | `save_checkpoint` | all | shared |  | 13 | 0 | 1 |
| [ ] | `set_locale` | all | private |  | 2 | 0 | 1 |
| – | `set_restore_policy` | all | shared | drop: as answer_restore | 1 | 0 | 1 |
| [ ] | `snapshot` | all | view | not called by the web UI (AI tools or unused) | 7 | 2 | 1 |
| [ ] | `undo` | all | history |  | 33 | 3 | 4 |
| [ ] | `unlock` | all | shared |  | 2 | 1 | 3 |
| – | `withdraw_restore` | all | history | drop: as answer_restore | 1 | 0 | 1 |

## M3 · composes: text (21)

| ☐ | Method | Apps | Effect | Notes | py | e2e | web |
|---|---|---|---|---|---|---|---|
| [ ] | `accept_proposal` | composes | command |  | 2 | 0 | 1 |
| [ ] | `add_paragraph_after` | composes | command | ids? check the description | 2 | 1 | 1 |
| [ ] | `add_paragraphs` | composes | command | not called by the web UI (AI tools or unused) | 8 | 0 | 0 |
| [ ] | `hold` | composes | shared | ids: offset, words | 3 | 0 | 3 |
| [ ] | `look` | composes | view | ids: offset, words | 5 | 0 | 3 |
| [ ] | `move_section` | composes | command |  | 1 | 0 | 1 |
| [ ] | `outline` | composes | read |  | 6 | 0 | 11 |
| [ ] | `page` | composes | view |  | 7 | 2 | 10 |
| [ ] | `paragraphs` | composes | view |  | 19 | 2 | 5 |
| [ ] | `proposals` | composes | view |  | 6 | 0 | 1 |
| [ ] | `propose` | composes | command | ids: end, start | 10 | 0 | 2 |
| [ ] | `propose_words` | composes | command | not called by the web UI (AI tools or unused) | 4 | 0 | 0 |
| [ ] | `read_paragraphs` | composes | read | not called by the web UI (AI tools or unused) | 3 | 0 | 0 |
| [ ] | `reject_proposal` | composes | command |  | 1 | 0 | 1 |
| [ ] | `replace_text` | composes | command | ids: end, start | 20 | 1 | 5 |
| [ ] | `replace_words` | composes | command | ids? check the description; not called by the web UI (AI tools or unused) | 5 | 0 | 0 |
| [ ] | `sections` | composes | read | not called by the web UI (AI tools or unused) | 1 | 0 | 0 |
| [ ] | `set_page` | composes | print |  | 3 | 0 | 0 |
| [ ] | `set_paragraph_language` | composes | command |  | 2 | 0 | 2 |
| [ ] | `set_style` | composes | command |  | 8 | 1 | 2 |
| [ ] | `set_words_language` | composes | command |  | 2 | 0 | 1 |

## M4 · Styles, palette, language, structure, tables, bibliography, names (65)

| ☐ | Method | Apps | Effect | Notes | py | e2e | web |
|---|---|---|---|---|---|---|---|
| [ ] | `add_bibliography_entry` | composes | command |  | 1 | 0 | 0 |
| [ ] | `add_table` | composes | command | ids: cols, offset, rows | 5 | 0 | 1 |
| [ ] | `apply_style` | all | command |  | 2 | 1 | 2 |
| [ ] | `bibliography` | composes | view |  | 1 | 0 | 1 |
| [ ] | `change_scheme` | composes, creates | command |  | 1 | 0 | 0 |
| [ ] | `change_style` | all | command |  | 7 | 2 | 1 |
| [ ] | `check_css` | all | read |  | 1 | 0 | 1 |
| [ ] | `contents` | composes, creates | read |  | 1 | 0 | 1 |
| [ ] | `continue_list` | composes, creates | command |  | 2 | 0 | 2 |
| [ ] | `delete_columns` | composes | command |  | 2 | 0 | 1 |
| [ ] | `delete_rows` | composes | command |  | 2 | 0 | 1 |
| [ ] | `delete_style` | all | command |  | 2 | 0 | 1 |
| [ ] | `deviate` | all | command |  | 1 | 2 | 3 |
| [ ] | `deviate_object_style` | all | command | not called by the web UI (AI tools or unused) | 2 | 1 | 0 |
| [ ] | `deviate_style` | composes | command |  | 2 | 1 | 1 |
| [ ] | `fields` | composes, creates | read |  | 2 | 0 | 2 |
| [ ] | `free_name` | all | read |  | 1 | 0 | 1 |
| [ ] | `hide_style` | all | command |  | 1 | 0 | 1 |
| [ ] | `indent_item` | composes, creates | command |  | 2 | 0 | 2 |
| [ ] | `insert_citation` | composes | command | ids: offset | 1 | 0 | 0 |
| [ ] | `insert_columns` | composes | command |  | 2 | 0 | 1 |
| [ ] | `insert_contents` | composes | command |  | 1 | 0 | 1 |
| [ ] | `insert_reference` | composes, creates | command | ids: offset | 1 | 0 | 2 |
| [ ] | `insert_rows` | composes | command |  | 2 | 0 | 1 |
| [ ] | `language` | all | view |  | 12 | 0 | 8 |
| [ ] | `list_start` | composes, creates | command |  | 2 | 0 | 2 |
| [ ] | `lists` | composes, creates | read |  | 2 | 0 | 1 |
| [ ] | `make_list` | composes, creates | command |  | 3 | 0 | 2 |
| [ ] | `merge_cells` | composes | command | ids: cols, rows | 3 | 0 | 1 |
| [ ] | `move_columns` | composes | command | not called by the web UI (AI tools or unused) | 2 | 0 | 0 |
| [ ] | `move_rows` | composes | command | not called by the web UI (AI tools or unused) | 2 | 0 | 0 |
| [ ] | `name_and_describe` | all | command |  | 4 | 1 | 1 |
| [ ] | `name_thing` | all | command |  | 1 | 1 | 1 |
| [ ] | `name_unnamed` | all | command |  | 1 | 0 | 1 |
| [ ] | `new_scheme` | composes, creates | command |  | 1 | 0 | 0 |
| [ ] | `number_headings` | composes, creates | command |  | 1 | 0 | 1 |
| [ ] | `palette` | all | view |  | 2 | 1 | 17 |
| [ ] | `reference_targets` | composes, creates | read |  | 1 | 0 | 0 |
| [ ] | `remove_contents` | composes | command |  | 1 | 0 | 1 |
| [ ] | `remove_scheme` | composes, creates | command |  | 1 | 0 | 0 |
| [ ] | `remove_table` | composes | command |  | 2 | 0 | 1 |
| [ ] | `rename_bibliography_entry` | composes | command |  | 1 | 0 | 0 |
| [ ] | `rename_style` | all | command |  | 2 | 2 | 2 |
| [ ] | `rename_thing` | all | command |  | 3 | 1 | 2 |
| [ ] | `replace_palette` | all | command |  | 1 | 0 | 0 |
| [ ] | `reset_scheme` | composes, creates | command |  | 1 | 0 | 0 |
| [ ] | `set_column` | composes | command |  | 2 | 0 | 1 |
| [ ] | `set_contents` | composes, creates | command |  | 1 | 0 | 2 |
| [ ] | `set_entries` | composes | command | not called by the web UI (AI tools or unused) | 2 | 0 | 0 |
| [ ] | `set_field` | composes, creates | command | ids: index | 1 | 0 | 1 |
| [ ] | `set_heading_level` | all | command |  | 1 | 0 | 1 |
| [ ] | `set_language` | all | print |  | 5 | 0 | 4 |
| [ ] | `set_object_style` | all | command | not called by the web UI (AI tools or unused) | 4 | 0 | 0 |
| [ ] | `set_paragraph_style` | all | command | not called by the web UI (AI tools or unused) | 4 | 0 | 0 |
| [ ] | `set_role` | all | command |  | 2 | 1 | 1 |
| [ ] | `set_style_numbering` | all | command |  | 1 | 0 | 0 |
| [ ] | `set_table_options` | composes | command |  | 2 | 0 | 1 |
| [ ] | `sort_rows` | composes | command |  | 2 | 0 | 1 |
| [ ] | `split_cell` | composes | command | ids? check the description | 2 | 0 | 1 |
| [ ] | `style_deletion` | all | read |  | 1 | 0 | 1 |
| [ ] | `style_model` | all | view |  | 1 | 0 | 0 |
| [ ] | `style_uses` | all | view |  | 1 | 0 | 1 |
| [ ] | `styles` | all | view |  | 9 | 3 | 6 |
| [ ] | `tables` | composes | read |  | 2 | 0 | 2 |
| [ ] | `thing_details` | all | read |  | 2 | 1 | 1 |

## M5 · Objects layer, shapes, pictures, containers (36)

| ☐ | Method | Apps | Effect | Notes | py | e2e | web |
|---|---|---|---|---|---|---|---|
| [ ] | `add_container` | all | command | ids: col, offset, row; differs per app | 8 | 1 | 3 |
| [ ] | `add_image` | all | command | ids: col, offset, row; differs per app | 10 | 3 | 3 |
| [ ] | `add_object` | all | command | ids: offset; differs per app | 20 | 5 | 3 |
| [ ] | `align_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `container_types` | all | view |  | 1 | 1 | 0 |
| [ ] | `containers` | all | view |  | 4 | 0 | 1 |
| [ ] | `describe_object` | all | command |  | 3 | 0 | 3 |
| [ ] | `distribute_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `dock_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `drop_object` | all | command |  | 1 | 0 | 1 |
| [ ] | `fill_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `group_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `images` | all | view |  | 4 | 2 | 0 |
| [ ] | `move_object` | all | command | ids: col, offset, row; differs per app | 10 | 2 | 4 |
| [ ] | `move_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `objects` | composes, computes | view | ids? check the description; differs per app | 16 | 9 | 10 |
| [ ] | `paste_objects` | all | command |  | 1 | 0 | 0 |
| [ ] | `remove_object` | all | command | differs per app | 10 | 3 | 4 |
| [ ] | `remove_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `reorder_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `resize_object` | all | command | ids: col, row; differs per app | 8 | 3 | 3 |
| [ ] | `restack_object` | all | command | not called by the web UI (AI tools or unused) | 1 | 0 | 0 |
| [ ] | `restack_objects` | all | command |  | 1 | 1 | 1 |
| [ ] | `rotate_object` | all | command | ids? check the description; differs per app | 7 | 0 | 2 |
| [ ] | `set_container_source` | all | command |  | 4 | 0 | 1 |
| [ ] | `set_text` | all | command | not called by the web UI (AI tools or unused) | 7 | 2 | 1 |
| [ ] | `set_wrap` | composes | command |  | 2 | 0 | 1 |
| [ ] | `shapes` | all | view |  | 6 | 2 | 1 |
| [ ] | `size_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `slide` | computes, creates | view | differs per app | 24 | 10 | 19 |
| [ ] | `stack_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `stretch_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `swap_objects` | all | command |  | 1 | 0 | 1 |
| [ ] | `take_out_object` | all | command |  | 1 | 0 | 0 |
| [ ] | `ungroup_object` | all | command |  | 1 | 0 | 1 |
| [ ] | `write_words` | all | command | differs per app | 3 | 0 | 1 |

## M6 · creates: slides, layouts, templates (26)

| ☐ | Method | Apps | Effect | Notes | py | e2e | web |
|---|---|---|---|---|---|---|---|
| [ ] | `add_placeholder` | creates | command |  | 1 | 2 | 1 |
| [ ] | `add_slide` | creates | command |  | 11 | 4 | 2 |
| [ ] | `change_template` | creates | command |  | 1 | 0 | 1 |
| [ ] | `change_theme` | creates | command |  | 2 | 0 | 1 |
| [ ] | `describe_layout` | creates | command |  | 1 | 0 | 1 |
| [ ] | `insert_agenda` | creates | command |  | 1 | 0 | 1 |
| [ ] | `layout` | creates | read |  | 4 | 6 | 2 |
| [ ] | `layouts` | creates | read |  | 2 | 4 | 1 |
| [ ] | `mark_placeholder` | creates | command |  | 1 | 0 | 1 |
| [ ] | `move_slide` | creates | command | ids: at | 2 | 0 | 1 |
| [ ] | `name_layout` | creates | command |  | 1 | 0 | 1 |
| [ ] | `new_layout` | creates | command |  | 1 | 2 | 1 |
| [ ] | `put_picture` | creates | command |  | 1 | 0 | 1 |
| [ ] | `remove_slide` | creates | command |  | 1 | 0 | 1 |
| [ ] | `save_as_template` | creates | read |  | 1 | 0 | 1 |
| [ ] | `set_print_setup` | creates | print |  | 2 | 0 | 1 |
| [ ] | `set_slide_layout` | creates | command |  | 1 | 3 | 1 |
| [ ] | `set_slide_notes` | creates | command |  | 4 | 1 | 1 |
| [ ] | `set_slide_time` | creates | command |  | 2 | 0 | 1 |
| [ ] | `set_snap` | creates | command |  | 2 | 0 | 1 |
| [ ] | `slides` | creates | view |  | 8 | 4 | 9 |
| [ ] | `template` | creates | read |  | 4 | 0 | 1 |
| [ ] | `template_change_preview` | creates | read |  | 2 | 0 | 1 |
| [ ] | `unmark_placeholder` | creates | command |  | 1 | 0 | 1 |
| [ ] | `update_layout_instead` | creates | command |  | 1 | 0 | 1 |
| [ ] | `update_layout_preview` | creates | read |  | 1 | 0 | 1 |

## M7 · computes: cells, formulas, names, charts, pivots, SQL (47)

| ☐ | Method | Apps | Effect | Notes | py | e2e | web |
|---|---|---|---|---|---|---|---|
| [ ] | `add_sheet` | computes | command |  | 19 | 1 | 2 |
| [ ] | `apply_named_style` | computes | command | ids: col, row | 1 | 0 | 0 |
| [ ] | `cell_style_at` | computes | view | ids: col, row; not called by the web UI (AI tools or unused) | 2 | 1 | 0 |
| [ ] | `cell_styles` | computes | view | ids: col0, col1, row0, row1 | 1 | 0 | 1 |
| [ ] | `cells` | computes | view | ids: col0, col1, row0, row1 | 28 | 2 | 14 |
| [ ] | `chart_figure` | computes | view |  | 4 | 0 | 0 |
| [ ] | `chart_kinds` | computes | read |  | 1 | 1 | 1 |
| [ ] | `charts` | computes | view |  | 4 | 2 | 1 |
| [ ] | `clear_cell_style` | computes | command |  | 1 | 1 | 1 |
| [ ] | `define_chart` | computes | command | not called by the web UI (AI tools or unused) | 2 | 0 | 0 |
| [ ] | `define_name` | computes | command | ids? check the description | 4 | 3 | 1 |
| [ ] | `define_pivot` | computes | command | ids: col, row | 1 | 0 | 1 |
| [ ] | `define_sql` | computes | command | ids: col, row | 1 | 1 | 1 |
| [ ] | `delete_pivot` | computes | command |  | 1 | 0 | 1 |
| [ ] | `forget_chart` | computes | command |  | 1 | 0 | 0 |
| [ ] | `function_help` | computes | read |  | 1 | 0 | 0 |
| [ ] | `functions` | computes | read |  | 2 | 0 | 0 |
| [ ] | `insert_chart` | computes | command | ids? check the description | 5 | 6 | 1 |
| [ ] | `move_to_sheet` | computes | command |  | 1 | 0 | 1 |
| [ ] | `move_to_slide` | computes | command |  | 1 | 2 | 1 |
| [ ] | `name_and_describe_range` | computes | command |  | 1 | 0 | 1 |
| [ ] | `names` | computes | view |  | 2 | 4 | 2 |
| [ ] | `number_formats` | computes | view |  | 1 | 0 | 0 |
| [ ] | `outcome_table` | computes | view | ids: col, row | 1 | 0 | 1 |
| [ ] | `pivot_sql` | computes | read |  | 1 | 0 | 1 |
| [ ] | `pivot_to_sql` | computes | command |  | 1 | 0 | 1 |
| [ ] | `pivots` | computes | read |  | 1 | 0 | 2 |
| [ ] | `preview_figure` | computes | read |  | 2 | 1 | 1 |
| [ ] | `print_setup` | computes, creates | view | differs per app | 2 | 0 | 3 |
| [ ] | `random_preview` | computes | read |  | 1 | 0 | 0 |
| [ ] | `random_state` | computes | view |  | 1 | 0 | 0 |
| [ ] | `remove_name` | computes | command |  | 1 | 2 | 1 |
| [ ] | `rename_name` | computes | command |  | 1 | 0 | 1 |
| [ ] | `resample` | computes | command |  | 1 | 0 | 1 |
| [ ] | `resize_lines` | computes | command | ids? check the description | 4 | 0 | 1 |
| [ ] | `set_cells` | computes | command | ids? check the description | 19 | 3 | 4 |
| [ ] | `set_print_page` | computes | print |  | 2 | 0 | 2 |
| [ ] | `set_random_seed` | computes | command |  | 1 | 0 | 1 |
| [ ] | `set_sheet_print` | computes | print |  | 2 | 0 | 1 |
| [ ] | `sheets` | computes | view |  | 9 | 3 | 3 |
| [ ] | `sizes` | computes | view | ids? check the description | 2 | 0 | 2 |
| [ ] | `sql_preview` | computes | read |  | 1 | 0 | 1 |
| [ ] | `structure` | computes | command | ids: at, count | 5 | 1 | 2 |
| [ ] | `tabs` | computes | view |  | 2 | 5 | 3 |
| [ ] | `trace` | computes | read | ids: col, row | 1 | 0 | 1 |
| [ ] | `update_chart` | computes | command |  | 2 | 2 | 1 |
| [ ] | `update_pivot` | computes | command |  | 1 | 0 | 1 |

## M8 · Cross-cutting: search, writing tools, fonts, scrapbook, replay, what-if, AI consent, help (43)

| ☐ | Method | Apps | Effect | Notes | py | e2e | web |
|---|---|---|---|---|---|---|---|
| [ ] | `add_font` | all | command |  | 1 | 0 | 1 |
| [ ] | `add_font_to_server` | all | command |  | 4 | 0 | 1 |
| [ ] | `ai_consent` | all | read | ids? check the description | 2 | 1 | 1 |
| [ ] | `as_of` | all | read |  | 2 | 0 | 2 |
| [ ] | `as_planned` | all | read |  | 1 | 0 | 1 |
| [ ] | `as_what_if` | all | read | not called by the web UI (AI tools or unused) | 1 | 0 | 0 |
| [ ] | `check_font_file` | all | read |  | 1 | 0 | 1 |
| [ ] | `font_file` | all | read |  | 1 | 0 | 0 |
| [ ] | `fonts_in_document` | all | read |  | 5 | 1 | 1 |
| [ ] | `get_fonts` | all | command |  | 1 | 1 | 0 |
| [ ] | `glasses` | composes | read |  | 2 | 0 | 0 |
| [ ] | `glasses_wear` | composes | private | ids? check the description | 3 | 1 | 0 |
| [ ] | `gloss_alternatives` | composes | read | ids: end, start | 2 | 1 | 0 |
| [ ] | `gloss_dismiss` | composes | private |  | 2 | 0 | 0 |
| [ ] | `help_search` | all | read |  | 3 | 0 | 0 |
| [ ] | `help_topic` | all | read |  | 3 | 0 | 0 |
| [ ] | `keep_server_fonts` | all | command |  | 1 | 0 | 1 |
| [ ] | `replace_font` | all | command |  | 1 | 0 | 1 |
| [ ] | `scrapbook` | all | read |  | 1 | 1 | 1 |
| [ ] | `scrapbook_add_image` | all | private |  | 1 | 0 | 0 |
| [ ] | `scrapbook_edit` | all | private |  | 1 | 0 | 0 |
| [ ] | `scrapbook_export` | all | read |  | 1 | 0 | 0 |
| [ ] | `scrapbook_file` | all | read |  | 1 | 0 | 0 |
| [ ] | `scrapbook_image` | all | read |  | 1 | 0 | 0 |
| [ ] | `scrapbook_jot` | all | private |  | 3 | 1 | 1 |
| [ ] | `scrapbook_make_folder` | all | private |  | 1 | 0 | 1 |
| [ ] | `scrapbook_mark_shared` | all | private |  | 1 | 0 | 0 |
| [ ] | `scrapbook_pin` | all | private |  | 1 | 0 | 0 |
| [ ] | `scrapbook_remove` | all | private |  | 1 | 0 | 0 |
| [ ] | `scrapbook_remove_folder` | all | private |  | 1 | 0 | 0 |
| [ ] | `scrapbook_rename_folder` | all | private |  | 1 | 0 | 0 |
| [ ] | `scrapbook_unpin` | all | private |  | 1 | 0 | 0 |
| [ ] | `search_find` | all | read | ids? check the description; differs per app | 4 | 0 | 1 |
| [ ] | `search_preview` | all | read | ids? check the description; differs per app | 3 | 0 | 1 |
| [ ] | `search_replace` | all | command | differs per app | 5 | 0 | 1 |
| [ ] | `set_ai_consent` | all | shared |  | 4 | 1 | 1 |
| [ ] | `thing_last_seen` | all | read |  | 2 | 1 | 1 |
| [ ] | `use_this_version` | all | command |  | 1 | 0 | 1 |
| [ ] | `what_if_apply` | all | private | not called by the web UI (AI tools or unused) | 1 | 0 | 0 |
| [ ] | `what_if_changes` | all | read | not called by the web UI (AI tools or unused) | 1 | 0 | 0 |
| [ ] | `what_if_commit` | all | command | not called by the web UI (AI tools or unused) | 1 | 0 | 0 |
| [ ] | `what_if_drop` | all | private | not called by the web UI (AI tools or unused) | 1 | 0 | 0 |
| [ ] | `what_if_start` | all | private | ids? check the description; not called by the web UI (AI tools or unused) | 1 | 0 | 0 |

## M9 · People, keys, redaction, peers (with the cryptography) (15)

| ☐ | Method | Apps | Effect | Notes | py | e2e | web |
|---|---|---|---|---|---|---|---|
| [ ] | `accept_owner` | all | people |  | 1 | 1 | 0 |
| [ ] | `add_user` | all | people |  | 13 | 1 | 1 |
| [ ] | `audit_log` | all | read |  | 2 | 0 | 3 |
| [ ] | `change_password` | all | people |  | 3 | 0 | 0 |
| [ ] | `change_role` | all | people |  | 5 | 1 | 1 |
| [ ] | `delete_document` | all | people |  | 3 | 0 | 2 |
| [ ] | `leave` | all | people |  | 6 | 0 | 1 |
| [ ] | `new_recovery_key` | all | people |  | 1 | 0 | 0 |
| [ ] | `propose_owner` | all | people |  | 1 | 1 | 1 |
| [ ] | `redact` | all | history |  | 3 | 0 | 1 |
| [ ] | `redaction_plan` | all | read |  | 3 | 0 | 1 |
| [ ] | `remove_person` | all | people |  | 3 | 0 | 1 |
| [ ] | `set_details` | all | people |  | 3 | 1 | 1 |
| – | `set_signing_key` | all | people | drop: device keys certified by the person key (cryptography paper, decisions 9-11) | 1 | 0 | 1 |
| [ ] | `users` | all | read | not called by the web UI (AI tools or unused) | 4 | 0 | 1 |

## M10 · Import, export, printing (6)

| ☐ | Method | Apps | Effect | Notes | py | e2e | web |
|---|---|---|---|---|---|---|---|
| [ ] | `download_claudia` | all | read |  | 5 | 0 | 0 |
| [ ] | `export_choices` | composes | read |  | 1 | 0 | 0 |
| [ ] | `export_claudia` | all | read |  | 6 | 0 | 0 |
| [ ] | `export_content` | all | read |  | 2 | 0 | 0 |
| [ ] | `export_office` | all | read | differs per app | 15 | 0 | 1 |
| [ ] | `report_output` | all | read |  | 1 | 0 | 2 |

## HTTP routes (63)

M11 is the administration of a shared server, after the documents work.

| ☐ | Route | Milestone |
|---|---|---|
| [ ] | GET `/api/health` | M2 |
| [ ] | GET `/api/protocol` | M2 |
| [ ] | GET `/api/docs` | M2 |
| [ ] | POST `/api/docs/lookup` | M2 |
| [ ] | WebSocket `/api/docs/{doc_id}/ws` | M2 |
| [ ] | WebSocket `/api/presence` | M2 |
| [ ] | POST `/api/uploads` | M10 |
| [ ] | POST `/api/uploads/{token}/place` | M10 |
| [ ] | GET `/api/admin/status` | M11 |
| [ ] | POST `/api/admin/setup-code` | M11 |
| [ ] | POST `/api/admin/setup` | M11 |
| [ ] | POST `/api/admin/login` | M11 |
| [ ] | POST `/api/admin/logout` | M11 |
| [ ] | GET `/api/admin/me` | M11 |
| [ ] | GET `/api/admin/reset-note` | M11 |
| [ ] | DELETE `/api/admin/reset-note` | M11 |
| [ ] | GET `/api/admin/admins` | M11 |
| [ ] | POST `/api/admin/admins` | M11 |
| [ ] | DELETE `/api/admin/admins/{name}` | M11 |
| [ ] | POST `/api/admin/admins/{name}/password` | M11 |
| [ ] | GET `/api/admin/settings` | M11 |
| [ ] | GET `/api/admin/settings/access-secret` | M11 |
| [ ] | PUT `/api/admin/settings/access-secret` | M11 |
| [ ] | POST `/api/admin/settings/access-secret/rotate` | M11 |
| [ ] | PUT `/api/admin/settings/ai` | M11 |
| [ ] | PUT `/api/admin/settings/typeset` | M11 |
| [ ] | PUT `/api/admin/settings/max-documents` | M11 |
| [ ] | PUT `/api/admin/settings/most-open-documents` | M11 |
| [ ] | PUT `/api/admin/settings/processes` | M11 |
| [ ] | PUT `/api/admin/settings/jobs` | M11 |
| [ ] | GET `/api/admin/documents/kept` | M11 |
| [ ] | GET `/api/admin/documents/in-use` | M11 |
| [ ] | GET `/api/admin/documents/held` | M11 |
| [ ] | POST `/api/admin/documents/held/{app}/{doc_id}/reopen` | M11 |
| [ ] | GET `/api/admin/ai/server` | M11 |
| [ ] | POST `/api/admin/ai/server/start-again` | M11 |
| [ ] | PUT `/api/admin/settings/name` | M11 |
| [ ] | PUT `/api/admin/settings/security` | M11 |
| [ ] | PUT `/api/admin/settings/writing` | M11 |
| [ ] | GET `/api/admin/fonts` | M11 |
| [ ] | POST `/api/admin/fonts/files` | M11 |
| [ ] | DELETE `/api/admin/fonts/files` | M11 |
| [ ] | POST `/api/admin/fonts/check` | M11 |
| [ ] | POST `/api/admin/fonts/collections` | M11 |
| [ ] | PATCH `/api/admin/fonts/collections/{card}` | M11 |
| [ ] | GET `/api/admin/fonts/collections/{card}/removal` | M11 |
| [ ] | DELETE `/api/admin/fonts/collections/{card}` | M11 |
| [ ] | PATCH `/api/admin/fonts/getting` | M11 |
| [ ] | GET `/api/admin/templates` | M11 |
| [ ] | POST `/api/admin/templates/check` | M11 |
| [ ] | POST `/api/admin/templates` | M11 |
| [ ] | DELETE `/api/admin/templates/{template_id}` | M11 |
| [ ] | GET `/api/fonts` | M8 |
| [ ] | GET `/api/fonts/{name}` | M8 |
| [ ] | GET `/api/templates` | M6 |
| [ ] | POST `/api/templates/{template_id}/upload` | M6 |
| [ ] | GET `/api/hyphenation` | M8 |
| [ ] | GET `/api/hyphenation/{sha256}` | M8 |
| [ ] | GET `/api/languages` | M8 |
| [ ] | GET `/api/{app_name}/protocol` | M2 |
| [ ] | GET `/api/{app_name}/docs` | M2 |
| [ ] | WebSocket `/api/{app_name}/docs/{doc_id}/ws` | M2 |
| [ ] | GET `/` | M2 |
