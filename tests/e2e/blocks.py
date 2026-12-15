"""The blocks the end-to-end tests run in on CI: each about ten minutes, grouped by risk (PROC-92).

Two shards of whole files ran past 45 minutes (Chromium) and 60 minutes (Firefox) on 2026-12-06, and a cancelled job
left no word of where the time went. The tests now run in named blocks side by side, one CI job each, in both
browsers: a red job names the area at once, and a block that hangs stops alone.

Risk, from what failed or ran long lately:

* ``high``: the object invariants of the three apps and what two people see of one object; the newest and largest
  files, the ones that ran into the time limits, and the ones with live collaboration waits.
* ``medium``: charts, fonts, printing and files, layouts and the text tools: real work in the page, a few slow waits.
* ``low``: accounts, places, consent and the servers themselves: dialogs and pages that rarely change.

Minutes are what each block took in Chromium on CI, estimated from the screenshots of the Firefox run of 2026-12-06
(``./run-e2e.sh --list`` shows them); the timings every CI job now keeps (``timings-*.jsonl``) are the ones to move
files by. Every ``test_*.py`` of ``tests/e2e`` is in exactly one block (``tests/test_run_e2e.py`` checks it), so a new
file has to be placed here before CI runs it. Standard library only: ``scripts/run_e2e.py`` reads this file before any
package is imported.
"""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class Block:
    """A CI job's share of tests/e2e: its name, its risk, the files (relative to tests/e2e), rough Chromium minutes."""

    name: str
    risk: str
    files: tuple[str, ...]
    minutes: int


RISKS = ("high", "medium", "low")

BLOCKS: tuple[Block, ...] = (
    Block("objects-composes", "high", ("specs/test_objects_in_composes.py",), 8),
    Block(
        "objects-computes-creates", "high", ("specs/test_objects_in_computes.py", "specs/test_objects_in_creates.py"), 8
    ),
    Block("objects-all-apps", "high", ("specs/test_the_same_in_all_three_apps.py", "specs/test_turning_drawn.py"), 7),
    Block(
        "objects-names",
        "high",
        (
            "specs/test_names.py",
            "specs/test_new_object_sizes.py",
            "specs/test_object_names.py",
            "specs/test_shot_names.py",
            "specs/test_objects_in_order.py",
            "specs/test_object_anchor.py",
        ),
        7,
    ),
    Block(
        "tables-sheets",
        "high",
        (
            "specs/test_tables.py",
            "specs/test_move_to_sheet.py",
            "specs/test_groups.py",
            "specs/test_stack_order.py",
            "specs/test_arrange_bar.py",
        ),
        7,
    ),
    Block(
        "charts-editing",
        "medium",
        (
            "specs/test_chart_editing.py",
            "specs/test_chart_channels.py",
            "specs/test_charts.py",
            "specs/test_computes_slides.py",
        ),
        6,
    ),
    Block(
        "charts-kinds",
        "medium",
        (
            "specs/test_chart_kinds_line_area_scatter.py",
            "specs/test_chart_kinds_pie_histogram_box_heatmap.py",
            "specs/test_chart_series_colours.py",
        ),
        4,
    ),
    Block(
        "fonts-print-files",
        "medium",
        (
            "specs/test_fonts_get.py",
            "specs/test_fonts_in_this_document.py",
            "specs/test_fonts_add_and_move.py",
            "specs/test_fonts_on_screen.py",
            "specs/test_fonts_kept_in_the_document.py",
            "specs/test_print_preview.py",
            "specs/test_export.py",
            "specs/test_download.py",
            "specs/test_office_files_without_waiting.py",
        ),
        6,
    ),
    Block(
        "layouts",
        "medium",
        (
            "specs/test_layout_editor.py",
            "specs/test_layouts.py",
            "specs/test_templates.py",
            "specs/test_menus_that_fit.py",
            "specs/test_slide_order.py",
        ),
        6,
    ),
    Block(
        "text-tools",
        "medium",
        (
            "specs/test_scrapbook.py",
            "specs/test_scrapbook_in_sheets_and_slides.py",
            "specs/test_glasses.py",
            "specs/test_spelling_glasses.py",
            "specs/test_deleting_a_style.py",
            "specs/test_caret.py",
            "specs/test_outline.py",
        ),
        5,
    ),
    Block(
        "people-places-servers",
        "low",
        (
            "specs/test_claude_consent.py",
            "specs/test_claude_provider.py",
            "specs/test_administrators.py",
            "specs/test_people.py",
            "specs/test_person.py",
            "specs/test_private_notes_dialogs.py",
            "specs/test_viewer.py",
            "specs/test_my_role_and_delete.py",
            "specs/test_shared_place.py",
            "specs/test_private_place.py",
            "specs/test_refusals.py",
            "specs/test_not_saved.py",
            "specs/test_document_restarted.py",
            "specs/test_requirements.py",
            "test_documents_between_servers.py",
            "test_things_have_names.py",
            "test_live_servers.py",
            "test_greeting.py",
            "test_computes_grid.py",
        ),
        6,
    ),
)

BY_NAME = {block.name: block for block in BLOCKS}


def block_of(file: str) -> Block | None:
    """The block that runs ``file`` (relative to tests/e2e, with ``/``), or None."""
    return next((block for block in BLOCKS if file in block.files), None)
