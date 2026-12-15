# claudia without a privileged replica: peer-to-peer design

Dec 14, 2026 · @M

claudia can work without a central server: every participant keeps a full replica of a document, edits it offline or together in real time, and all replicas converge. Text merges character by character, properties merge one at a time, and locks prevent clashes in live sessions. Whatever cannot be merged without someone losing work arrives as a branch, and the people concerned are told. All 117 of claudia’s commands fit this design.

## Goals

1. **No privileged replica.** Any replica can serve any other; a document works on one laptop, between a few colleagues or across many servers.
2. **You keep control of your document.** Nobody’s work changes another person’s replica without them knowing.
3. **Nothing is lost silently.** A merge either keeps everybody’s work or turns into a branch that someone decides about.
4. **Live work stays smooth.** In a real-time session people see each other’s edits at once and never get branches for ordinary editing.
5. **Everything has a name.** Commands point at things, never at places that move when others edit.

## Decisions

### Replicas and people

| # | Decision | Why |
| --- | --- | --- |
| 1 | Every participant runs a local server with a full replica of the document: its history and all its branches. No replica is privileged. | Offline work, any scale and no single point of failure need every replica to be complete. |
| 2 | A user is an encryption key with a label and a password. A signature proves who holds the key, not which real person that is. | Without a central server there is no account database; a key is what can be checked on every replica. |
| 3 | Creating a document makes its unique id, its owner and a recovery key. | Replicas of one document recognise each other by the id and can meet and merge; the owner can act for the document (redaction, breaking a lost lock). |

### Steps

| # | Decision | Why |
| --- | --- | --- |
| 4 | Every step is made where it is typed: the author’s own program gives it its id and time and signs it. | There is no server to append and number steps; a signature made by the author proves authorship on every replica. |
| 5 | Every id begins with a short random id of the device that makes it, followed by a counter (as in Articulated). Consecutive steps are stored as runs. | Ids are unique without asking anyone, so no check against ids in use is needed; runs keep typing compact. |
| 6 | Order comes from each step’s parents and from Lamport timestamps. The UTC time on a step is for people only. | Device clocks drift and cannot order steps; causality can. |
| 7 | Peers sync while both are online, and anyone who has a step passes it on, not only its author. | A device that was away catches up from whoever is there. |

### Naming

| # | Decision | Why |
| --- | --- | --- |
| 8 | Commands address named things, never positions: text offsets become character ids, spreadsheet rows and columns get ids as table rows and columns have, places in a list become position keys. “B7” is only how a cell is shown. | A position shifts when someone else edits; a name does not, so two edits made at once can both apply. |
| 9 | A paragraph is a marker in the character sequence. The marker’s id is the paragraph’s id; the paragraph runs to the next marker. Enter inserts a marker, joining deletes one. | Splitting and joining become ordinary character edits that merge like typing; for people the paragraph stays a thing, with its style, references and locks on the marker’s id. |
| 10 | Text is stored as runs in a B+ tree whose nodes count the characters below them. | Finding a position stays fast in long documents: 2–3 µs per insert at 50,000 characters, against 430 µs for a flat list of runs. |

### Merging

| # | Decision | Why |
| --- | --- | --- |
| 11 | For merging, properties are as fine as possible: one register per CSS property, colour role, cell, placeholder binding. For people nothing changes: a style stays one unit, as strict as today. | Two people changing different properties of one thing then never clash. |
| 12 | Merges that lose nothing happen by themselves. Whatever cannot be merged without someone losing work arrives as a branch, and everyone concerned is told. | Keeps goal 3 everywhere, with one rule instead of a rule per command. |
| 13 | All offline work arrives as a branch. A device with no peer connection writes on a branch of its own; when it meets the others again, the branch is offered for merging. | You keep control of your document and your changes: offline work never lands in it unseen. It also means a long absence cannot win or lose by its timestamps. |
| 14 | When a removal crosses an edit or a new use (neither saw the other), the work stays and the removal goes to a branch; both people are told. | Keeping work is better than merging down to what both had; a removal is easy to repeat, lost work is not. |
| 15 | Two things given the same name at once (two sheets called “Costs”): the later gets a suffix and both people are told. | Nothing is lost, so no branch is needed. |
| 16 | A sort is a setting (“sorted by column C”) that every replica applies. | Rows added meanwhile fall into place, instead of two orders clashing. |
| 17 | A mark on text (a proposal, a language) runs from character id to character id; whether it grows when someone types at its edge follows Peritext. | Marks survive concurrent typing, with known behaviour at their edges. |
| 18 | Words in table boxes and speaker notes are edited by character operations, not as one whole value. | Two people can write in the same box at once. |
| 19 | Derived values (slow formula results, pictures of containers, font pins) are not sent as steps: every replica computes them, or the first to compute shares the result as a cache outside the history. | They follow from the document; sending them would make clashes out of facts. |
| 20 | Restoring a checkpoint starts a branch from it; each person switches when they choose, and the line they leave stays. | No one restores for everybody, so no consent among editors is needed. |
| 21 | Merging a branch back is an edit like any other: it waits for locks held on the parts it touches. | A merge must not overwrite what someone is working on right now. |

### Locks

| # | Decision | Why |
| --- | --- | --- |
| 22 | Locks stay and forbid editing. | Preventing a clash is better than resolving one, and it is how people work in claudia. |
| 23 | These parts can be held: n words on each side of a cursor; a selected object; cells; table rows and columns; a whole block of paragraphs before a move; a whole slide or sheet before its removal; a style while someone changes it (taken when its dialog or CSS editor opens, held like a selected object). Every command that changes a style takes the style’s lock, and giving something a style touches it. | Each covers a kind of work that would otherwise clash: words are what people see, a block lock makes a paragraph move safe, a removal lock keeps work from landing on something about to go, and a style lock keeps two people from editing one style at once. |
| 24 | Two claims at once: the smaller (Lamport timestamp, device id) wins. | Every replica reaches the same winner without asking anyone. |
| 25 | Every replica checks locks. The author’s program refuses edits to a part it knows is held. A step that touches a held part without the lock claim in its past is accepted as a pending step and stays hidden until the release; it then counts as made after the release, and both people are told it was pending. Claims and releases are signed and causally ordered, but stay out of the document’s content history. | Live sessions get no branches for near-collisions, and all replicas stay in agreement (see “How locks work between peers”). |
| 26 | Lock sessions: while a part is held, others see a preview of the holder’s typing, not its history; only text typed in the session can vanish; the release is ordinary id operations; history records the session’s result, not each keystroke. | Fewer and larger steps to send and keep; nobody else’s text is touched. |

### Redaction

| # | Decision | Why |
| --- | --- | --- |
| 27 | A redaction is signed by an owner, and every honest replica removes the content. Each step’s content has its own key, so later readers and relays can be kept from it. | Content cannot be recalled from replicas outside one’s control, so this is the strongest guarantee possible, and no weaker in kind than with a central server. |

## How locks work between peers

Without a server, a lock claim travels to the others like a step, and may arrive after an edit to the same words. Ana holds a few words; Ben’s program has not yet heard of her lock and he types there; his step reaches the others after her lock did.

Refusing such a step on receipt would split the replicas: one saw the lock first, another saw Ben’s step first, and they would never agree again. So every replica decides from the step itself, which all replicas see alike: was the lock claim in the step’s past (its parents) or not?

1. Lock claims and releases travel as signed, causally ordered messages, but outside the content history.
2. A step that touches a held part and did not know the lock is accepted as a pending step, hidden on every replica until the release. Ben sees his words marked as pending; Ana sees nothing until she lets go.
3. On release the pending step counts as made after the release: every replica orders it by the release’s Lamport timestamp first. Text merges by ids as usual; a property value is simply the later edit. Both people are told the step was pending.
4. A lock whose device disappears is released by its own program after a timeout; if the device never comes back, an owner of the document signs a release.

The price is hiding steps per region until a release, in every replica and every app. In return, branches are an offline matter (decision 13), apart from rare online clashes on something nobody holds, such as two people moving one slide at once.

## Commands

Every command of claudia (at commit 52af93e), with how it travels and which decisions settle it. “Text ±n” is n words on each side of the cursor.

### Text (11)

| Command | Does | Travels as | Lock | Decisions |
| --- | --- | --- | --- | --- |
| `composes.AcceptProposal` | Accept a proposal: replace the span | delete the span’s ids, insert a run after the character before it | text ±n | 8 |
| `composes.JoinParagraphs` | Join a paragraph to the one before | delete the paragraph marker | text ±n | 9 |
| `composes.SplitParagraph` | Cut a paragraph in two | insert a paragraph marker | text ±n | 9 |
| `core.DeleteText` | Delete characters | delete id ranges | text ±n | 8 |
| `core.InsertText` | Type text | insert a run after a character id | text ±n | 8 |
| `core.SetField` | Change a field (a reference’s Show As) | each field has its own id; a change sets a property | text ±n | 8, 11 |
| `core.SetParagraph` | Put a whole paragraph into an object | character ops and markers, plus property sets | object | 8, 9 |
| `core.SetText` | Replace the text of a text box or shape | character ops | object | 8 |
| `composes.Propose` | Put a proposal on a span | a mark from character id to character id | text ±n | 17 |
| `composes.SetWordsLanguage` | Language of some words | a mark from character id to character id | text ±n | 17 |
| `core.SetEntries` | Put words in table boxes | per box: character ops | table rows/cols | 18 |

### Properties (46)

These 42 travel as “set property P of thing X to V”, one register per property (decision 11). Different properties merge by themselves; locks keep two people from setting the same one online (22–25); offline it is on a branch (13).

| Command | Does | Lock |
| --- | --- | --- |
| `composes.RenameBibliographyEntry` | Name of a bibliography entry | none |
| `composes.ResolveProposal` | Accept, reject, reopen, withdraw a proposal | none |
| `composes.SetObjectWrap` | How text flows round an object | object |
| `composes.SetPageSetup` | Paper, margins, page numbers | none |
| `composes.SetParagraphLanguage` | Language of whole paragraphs | text ±n |
| `composes.SetStyle` | Give a paragraph another style | text ±n |
| `computes.SetPivot` | A pivot table’s definition | none |
| `computes.SetPrintPage` | How the workbook is printed | none |
| `computes.SetRandomSeed` | The seed of random numbers | none |
| `computes.SetSheetPrint` | How one sheet is printed | none |
| `core.ChangeList` | A list’s scheme, start, name | none |
| `core.ChangeScheme` | A numbering scheme’s definition | none |
| `core.ChangeStyle` | Set or remove properties of a style | style |
| `core.DescribeObject` | Alternative text, or decorative | object |
| `core.DescribeThing` | Description of a paragraph, slide, sheet, range | none |
| `core.KeepFont` | Pin a font family to files kept in the document | none |
| `core.KeepServerFonts` | Keep the server’s fonts on or off | none |
| `core.RenameStyle` | A style’s name | style |
| `core.RenameThing` | Name of an object, slide or sheet | object |
| `core.ReplacePalette` | Replace the palette: one register per colour role | none |
| `core.ResizeObject` | New frame: place and size | object |
| `core.RotateObject` | Turn an object | object |
| `core.SetColumn` | A table column’s settings | table rows/cols |
| `core.SetGenerated` | Make a paragraph a table of contents, or change its options | text ±n |
| `core.SetHeadingLevel` | Which heading level a style gives | style |
| `core.SetLanguage` | The document’s language | none |
| `core.SetListItem` | Make a paragraph a list item, at a level | text ±n |
| `core.SetObjectStyle` | An object’s box style | object |
| `core.SetParagraphStyle` | The style of an object’s words | object |
| `core.SetRole` | The colour of one colour role | none |
| `core.SetSnap` | Snap an object to the grid or not | object |
| `core.SetStyleHidden` | Hide a style from the menus | style |
| `core.SetStyleNumbering` | Which list numbers a heading style | style |
| `core.SetTableOptions` | A table’s options | table rows/cols |
| `core.UpdateAsset` | Change an asset in place (a chart’s range, a container’s text) | object |
| `creates.DescribeLayout` | What a layout is for | none |
| `creates.HideLayout` | Hide a layout from the choice | none |
| `creates.RenameLayout` | A layout’s name | none |
| `creates.SetPlaceholder` | Make a layout object a placeholder | object |
| `creates.SetPrintSetup` | How the presentation is printed | none |
| `creates.SetSlideTime` | A slide’s planned time | none |
| `creates.SetTemplate` | Which template the deck came from | none |

The other four:

| Command | Does | Travels as | Lock | Decisions |
| --- | --- | --- | --- | --- |
| `composes.SetLanguage` | Old name of core.SetLanguage, kept so old logs open | nothing to send: an alias | none | — |
| `core.SetMerge` | Merge or split table boxes | a merge as a property; two overlapping merges at once: the one that would be lost arrives as a branch | table rows/cols | 11, 12 |
| `creates.SetSlideNotes` | A slide’s speaker notes | character ops | none | 18 |
| `core.MoveObject` | Put an object at a new place | within one holder: new coordinates; into another: a parent change, as ChangeGroup | object | 11, 12 |

### Create and remove (25)

Every new thing gets a device-made id (5) and, where it has a place, a position key (8). A removal either takes a lock first (slides, sheets) or, when an edit or a new use crosses it, goes to a branch while the work stays (14).

| Command | Does | Travels as | Lock | Decisions |
| --- | --- | --- | --- | --- |
| `core.CreateList` | Start a list | add by a device-made id | none | 5 |
| `core.CreateScheme` | Add a numbering scheme | add by a device-made id | none | 5 |
| `core.CreateStyle` | Add a style at a place in the list | add by id; place as a position key | none | 5, 8 |
| `core.DefineAsset` | Take an asset (chart, container) in | add by a device-made id | none | 5 |
| `core.DefineTable` | Take a table’s definition in | add by a device-made id | none | 5 |
| `composes.AddBibliographyEntry` | Add a BibTeX entry at a place | add by id; place as a position key | none | 5, 8 |
| `composes.RemoveBibliographyEntry` | Remove a bibliography entry | remove; a citation added meanwhile stays, the removal goes to a branch | none | 14 |
| `computes.AddSlide` | Add a slide to the computes tabs | add by id; place as a position key | none | 5, 8 |
| `computes.RemoveName` | Take a name away | remove; a formula using it meanwhile stays, the removal goes to a branch | none | 14 |
| `computes.RemoveSheet` | Remove a sheet | lock the sheet, then remove; formulas pointing at it show #REF | sheet | 23, 25 |
| `computes.RemoveSlide` | Remove an empty slide | lock the slide, then remove | slide | 23, 25 |
| `computes.TakeBackSlide` | Undo of AddSlide | as RemoveSlide | slide | 23, 25 |
| `core.AddObject` | Put a text box, shape or image somewhere | add by id; place in the stack as a position key | none; refused while the slide is locked | 5, 8, 23 |
| `core.ForgetAsset` | Let go of an asset nothing uses | remove; a use added meanwhile stays, the removal goes to a branch | none | 14 |
| `core.ForgetTable` | Let go of a table no object shows | as ForgetAsset | none | 14 |
| `core.RemoveList` | Remove a list | as ForgetAsset | none | 14 |
| `core.RemoveObject` | Take an object away | remove; an edit made meanwhile stays, the removal goes to a branch | object | 14 |
| `core.RemoveScheme` | Remove a numbering scheme | as ForgetAsset | none | 14 |
| `core.RemoveStyle` | Remove a style | as ForgetAsset | style | 14, 23 |
| `creates.AddSlide` | Add an empty slide at a place | add by id; place as a position key | none | 5, 8 |
| `creates.DefineLayout` | Add a layout at a place | add by id; place as a position key | none | 5, 8 |
| `creates.RemoveLayout` | Remove a layout no slide follows | remove; a slide made to follow it meanwhile stays, the removal goes to a branch | none | 14 |
| `creates.RemoveSlide` | Remove an empty slide | as computes.RemoveSlide | slide | 23, 25 |
| `computes.AddSheet` | Add a sheet at a place | add by id; place as a position key; a name taken twice at once gets a suffix | none | 5, 8, 15 |
| `computes.DefineName` | Give cells a name, or point it elsewhere | a name taken twice in one scope at once gets a suffix | cells | 8, 15 |

### Order and containment (15)

| Command | Does | Travels as | Lock | Decisions |
| --- | --- | --- | --- | --- |
| `core.DeleteColumns` | Delete table columns | delete by column id | table rows/cols | 8 |
| `core.DeleteRows` | Delete table rows | delete by row id | table rows/cols | 8 |
| `core.InsertColumns` | Insert table columns behind named columns | insert after a column id | table rows/cols | 8 |
| `core.InsertRows` | Insert table rows behind named rows | insert after a row id | table rows/cols | 8 |
| `core.RestackObject` | Bring to front, send back | a new position key in the stack; two moves of one object at once: the one that would be lost arrives as a branch | object | 8, 12 |
| `core.SetColumnOrder` | Reorder table columns | a move per column; clashes as RestackObject | table rows/cols | 8, 12 |
| `creates.MoveLayout` | Move a layout in the list | a new position key; clashes as RestackObject | none | 8, 12 |
| `creates.MoveSlide` | Move a slide in the order | a new position key; clashes as RestackObject | none | 8, 12 |
| `core.SetRowOrder` | Move or sort table rows | a move per row; a sort as a setting | table rows/cols | 8, 16 |
| `creates.SetSlideLayout` | Let a slide follow another layout | a property plus one register per placeholder binding | none | 11 |
| `composes.MoveParagraphs` | Move paragraphs before another one | lock the block, then move the stretch between its markers | block | 9, 23 |
| `core.ChangeGroup` | Put an object into a group or out of one | a parent per object; a loop, or two moves of one object at once, arrives as a branch | objects | 12 |
| `core.GroupObjects` | Make a group of objects | as ChangeGroup | objects | 12 |
| `core.RebaseStyle` | Put a style under another parent style | a parent per style; a loop or two rebases at once arrives as a branch | style | 12, 23 |
| `core.UngroupObject` | Let a group go | as ChangeGroup | objects | 12 |

### Grid (7)

| Command | Does | Travels as | Lock | Decisions |
| --- | --- | --- | --- | --- |
| `computes.RenameName` | Rename a name | formulas point at the name’s id, so a rename is one property | none | 8, 11 |
| `computes.ResizeLines` | Row heights, column widths | one register per row or column id | cells | 8, 11 |
| `computes.RestoreCharts` | Give charts their cells back after a structural edit | not needed: charts point at row and column ids | none | 8 |
| `computes.RestoreNames` | Put names back (part of undo) | not needed: names point at ids | none | 8 |
| `computes.SetCellStyle` | Style of a cell area | registers keyed by row and column ids | cells | 8, 11 |
| `computes.SetCells` | Set or clear cells | one register per cell | cells | 8, 11 |
| `computes.Structure` | Insert or delete rows or columns | row and column ids, inserted and deleted like characters | cells | 8 |

### History and derived values (13)

| Command | Does | Travels as | Lock | Decisions |
| --- | --- | --- | --- | --- |
| `computes.Resample` | New random numbers | a counter: increments from several peers add up | none | — |
| `core.Batch` | Several commands as one undo step | sent together; each part follows its own kind | as its parts | — |
| `core.Checkpoint` | A label on a state (File ▸ Save) | a label on a version vector | none | 6 |
| `core.Import` | First entry of an imported document | the first step: the imported state | none | 4 |
| `core.Setup` | What a new document starts with | the creator’s first steps | none | 3, 4 |
| `core.WithFontPins` | A step plus the font pins it asked for | step and pins sent together | none | — |
| `core.Redacted` | A command after redaction | kind and ids stay; the content is gone | none | 27 |
| `core.Redaction` | The record that steps were redacted | owner-signed; every honest replica removes the content | none | 27 |
| `core.Restore` | Go back to a checkpoint | a branch from the checkpoint | none | 20 |
| `core.Switch` | Go back to an earlier line | switch to a branch; the line left stays | none | 20 |
| `computes.ApplyCalculated` | A result for a slow formula | not sent: every replica calculates | none | 19 |
| `core.FollowUp` | What follows a step (a container’s picture) | not sent: derived, or shared as an asset | none | 19 |
| `core.PinFonts` | Pin font families to files | a set of pins made by whoever adds the font | none | 19 |

## Consequences for claudia today

| Today in claudia | Becomes |
| --- | --- |
| D11: a cursor locks ±n words | kept as the text lock; checked by every replica (25) |
| D45: revisions are (branch, seq), numbered by the server | device id plus counter (5) |
| D47: the server refuses a command on a held region | the author’s program refuses; every replica holds back crossing steps (25) |
| D48, D51, D52: a restore forks the document and needs everybody’s consent | a restore is a personal branch; no consent needed (20) |
| D535: a uid is never twice on a server | replicas of one document meet and merge (1, 3) |
| D782: deleting a style is refused while it is used | between peers the deletion goes to a branch and the use stays (14) |
| D2204: the client signs after the server appended a step | the author’s program signs when it makes the step (4) |
| Locks cover text, cells, tables and objects | add the paragraph block, slide or sheet before removal, and style locks (23) |
| wire.fresh\_id makes ids on the server | ids are made on the device (5) |

Unchanged: D17 (locks are regions, never stored in the log), D533 (the document’s uid), D550 (references point at ids), D1223 (selecting an object holds it).

## Open work

- **UX prototype:** how an offline branch is offered on reconnect (13); how “your step was pending until Ana’s lock ended” is shown (25); how the person whose removal went to a branch is told (14).
- **Spike:** pending steps on text in peer-text (25); later a move for a stretch of text and Kleppmann’s move for trees (groups, style parents), which would let some moves merge instead of branching.
- **Limit to watch:** online clashes on something nobody holds (two people moving one slide at once) still make a branch (12).

## References

- Weidner, “Text Editing with Character IDs: Collaboration Made Simple”, and the Articulated library.
- Litt et al., Peritext: rich-text marks for collaborative editing.
- Kleppmann et al., moving list items (2020) and a move operation for trees (2021).
- Roh et al., RGA: the ordering of concurrent inserts.
- peer-text: the Rust spike of decisions 4–10 and 22–26.
