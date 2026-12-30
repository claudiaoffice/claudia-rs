# E18.10 · The page of the document

Slice L of "The slices of printing" in `doc/notes/e18-10-build-plan.md` (Taiga #1239). Decisions: D3287 (one value, on main), D3288 (a page that
can't be printed), D3289 (asking changes nothing), and the amendment of 2026-12-30 to D3207 (a page changed apart is not writing). Nothing in the window uses it yet but the line in the history.

| Where | What |
| --- | --- |
| `claudia-exchange`, `page_setup.rs` | `PageSetup`: the plain value and its limits. No `PageSetup` that can't be printed can be made |
| `claudia-page` (new, below the engines) | The register `page`: `page_of` reads it, `set_page` is the lowering function, `only_sets_page` tells the history. `page_to_bytes` and `page_from_bytes` for views |
| `claudia-server`, `host/document_host/commands.rs` | The way of commands (D3304), `page`, `set_page`, and `tell_page` of the finishing step |
| … `document_host/history_lines.rs` | `LineDescription`: the page, or what the text says of the step |
| … `window/page_methods.rs` | `page`, `set_page` and the event `page` in protocol 4 |
| … `document_host/written.rs` | `is_writing`: what counts as having written apart (D3207), and `lacks_what_was_written` |
| `claudia-composes`, `compose_view.rs` | The page in the view, format 2 |

**What happens at `set_page`.** The window's task makes a `PageSetup` of what came, or refuses it. The document host checks that the person
may edit, ends what this window types, lets `claudia_page::set_page` say what the step is, and makes it on main. The finishing step tells each window
`page` when the page is another than it told last, then the line in the history. So the event also comes after a step of another device, a merge, or
the removal of a person whose page no longer counts.

## For the preview (slice O)

- **Ask** `page` when the preview opens, and follow the event `page`. `set_page` answers after the event. All lengths are in mpt.

```json
{"id": 7, "method": "set_page", "params": {"setup": {"width": 419528, "height": 595276, "orientation": "portrait", "margins": [70866, 70866, 70866, 70866], "page_numbers": true}}}
```

- **The paper has no name.** Find it in `PAPER_SIZES` by width and height; one that isn't there is the person's own size. Allow a few hundred mpt
  of difference: Word counts in twentieths of a point, so its A4 is not exactly ours.
- **"Her own size" is a choice of the bar,** not of the document: somebody who types 210 × 297 gets A4.
- **Words for refusals:** `no_room` (scenario "Margins that leave no room") and `paper_size`. `forbidden` comes for who may only look and who is
  out; the bar should not offer them the choices, by the welcome's `role` and `out`.
- **The layout's own check is a little weaker:** `pageGeometry` tries the margins only as the page lies, the device also turned.
- **`snapshot` lacks what others are typing** (D3258). The window has the previews already; `text_to_export.rs` shows how they lie over the text.
  Send Ana's last words first, as an export does.
- **"The document has changed" can't go by the version alone.** When Ana's own typing ends by itself after a pause, the version moves
  and the words are the ones on her pages already.
- **A page changed apart is not writing** (D3207): it keeps nobody's words on a branch.

## Who only changed the page has not written

Whether two people wrote beside each other is decided in these places, and all ask `is_writing`:

| Place | What it decides |
| --- | --- |
| `meet`, by `lacks_what_was_written` | Whether somebody wrote here that the other end lacked |
| `what_others_wrote` | Whether others wrote, at a meeting and when the last place was removed (D3218) |
| `last_made_here` | The last step written here that another should have seen |
| `keep_who_also_wrote` | Who wrote in a copy of the file (D3226), and while no place was left |
| `first_to_write_beside_main` | Whose branch is kept when a connection goes before it is caught up |

- *Not asked:* `note_branches_of` lists branches of people who count only now, and a page is never on a branch. `others_wrote` in
  `file_in_time.rs` asks whether the document was ever on another device, for which a page is as good as a letter. `typed_unseen` is of
  typing only.
- *Why no words can be lost by it.* Leaving out steps that hold no words can only change the answer when one side has no words the other
  lacked. A step still waiting for what it follows counts as writing, as before.
- *How it is tested:* `tests/offline/page_apart.rs`. One test lets anything happen to two devices, with the changes of the page and
  without them, and both runs must end with the same texts, branches and notes. It ran with 3,000 random courses once.
- *A value that joins the page* is added to `is_writing`, once it is read from main on every branch.

## For the files (slice N)

- `PageSetup` is an exchange value: `ExchangeText` can hold one, and the mappings can use it, as they may not use the kernel.
- An import adds `claudia_page::set_page(&Registers::default(), &page)` to the creating step. It gives nothing for the default page, which
  is right: a document without the register has that one.
- `PageSetup::new` refuses what a file may well have: a page of 20 mm, or margins without room. The mapping decides what to do then and
  tells of it.
- An export takes `DocumentHost::page`.
- Bring sizes close to a known paper to exactly that paper, so that a file that goes out and comes back has the same page.

## For later commands (styles, New Slide)

**They can use** `DocumentHost::command`: the check of who may, the end of the window's typing with every word in the document after it, one step,
the store's failure, the request as cause, and everybody told. A command that sets another value of the whole document, such as its
language, needs only a lowering function.

**They have to add,** and until then the way refuses them as not in this build (`sets_a_value_of_the_document`):

1. *The branch.* A style belongs on the branch its author works on, not on main. A first step made on an offline branch starts
   it. `TextTyping` must be told, or the next letter starts a second branch.
2. *What another window of the same device holds.* The kernel lets an opening edit under its own claim, so it doesn't refuse. Typing
   refuses or ends that session first (`Sessions::edit`); a command has to do the same.
3. *Whose content.* The lowering function reads main now. It then has to read the branch as its author sees it.
4. *Provisional ids.* A command that names characters has to have them resolved after the typing ended (`ProvisionalIdDoor`).
5. *An answer and a refusal of the lowering function,* such as the id of a new slide, or "no such style". The page needs neither: its
   refusal comes from making the value.
6. *How windows are told.* `tell_page` compares one value with the one told last. A list of slides needs more.

A held part is refused with who holds it, as for typing: the kernel checks, and `sessions::refusal` translates. No value of the whole document is ever held.

**Names in the file.** `page` is a register of the document, beside `name`, `import-format`, `import-file` and `import-losses`. No test yet
finds two crates that use one name; E18.15 brings it.

## What E18.15 and E18.9 meet

- *E18.15, "Texts have names":* `DocumentHost` has the module `commands` and the field `page_told`. A history line has a `LineDescription`
  instead of composes' `StepDescription`; what each part says of a step goes there. The layer "shared parts" is in `layering.rs`, and
  `claudia-text` belongs in it.
- *E18.9:* views are in format 3 (with the ids of D3278), and `ComposeView` has `page()`. A device that makes views needs nothing more: the page depends on the same
  three things as the text (D3269).

## Assumptions

- Who is out of the document can't change its page, but can still see it, as they can copy the text.
- Choosing the page the document has already makes no step and no line.
- Turning a page keeps its margins where they are as the page lies: the top one stays on top.
- The line in the history says only that the page changed, not to what.
- A step that changes the page and something else is told as the something else. claudia makes none.

## New dependencies

None from outside: `claudia-page` uses `serde` and `serde_json` as `claudia-office` does.

## Mutants

`cargo mutants --in-diff` on the slice's code, under a cap of 20 GB, with 24 random cases for a property test: 102 mutants, 20 of which do not build.
None survives. One did at first, in `list_steps`, and has a test now
(`words_on_main_have_no_line_on_a_branch_that_lacks_them`). Five run into the time limit, since a window or a look at the file then waits for an answer
that never comes: `serve_window`, `finish` and three in `check_file`, which only moved.

On the change to D3207, under the same cap: 35 mutants, 34 caught and one that does not build.
