# Open points

What we know is missing or could be better, and is no story yet. An agent reads this list at the start of every story and
brings the owner only the points that the story touches. Rules:

- One point is a few lines: what it is, and **when it matters**. The number is the Taiga task it came from;
  the task may be deleted, so the point says all that is still needed.
- A point that a story takes up, or that is done, is deleted here in the same pull request.
- Bugs are not here: they are Taiga issues. What the owner decides to build is a story.

## What a person would notice

- **Undo and redo.** Ctrl+Z does nothing in the window yet; the device can already undo inside the typing going on. When a
  change can't be undone because someone changed the same thing later, undo skips it, and the window should say so and name
  what Ctrl+Z will undo next. The device also has to tell the window, and everyone who sees the preview, what an undo inside
  the typing took back: letters can come back under the ids they had while typed, and the text must not jump when the
  typing ends. *Matters when* undo becomes a story. (#1129, #1073, #1090)
- **The side panel beyond the history.** Chat between people, checkpoints and branches say "not in this build yet". Each is
  probably a story of its own. *Matters when* one of them is wanted. (#1147)
- **The sealed download and the exit record.** "Download" in the menu does nothing yet, and nothing notes what left a document in
  readable form (an export, a print): who, when and what. The owner decided on 2026-12-27 that both get a story of their own, not
  E18.9 or E18.10. *Matters when* a document can be exported or printed, E18.10. (#994, #995)
- **A text written apart that comes in pieces.** You wrote offline and are back on main. If somebody else wrote offline too, and the rest of
  their text comes only then, from another device, you are not told of it. Nothing is lost: it is on their branch. *Matters when* three or
  more devices are often apart. (D3266)
- **The bar for who may only look.** Not connected, it says that what you write is kept, though they write nothing. Needs a mock.
  *Matters when* people are invited who may only look. (#1214)
- **A full or failing disk.** The document closes until claudia is started again. It could stay on the screen, readable, and
  say why typing is refused. Needs a mock. *Matters when* people other than us keep real documents in claudia. (#1119)
- **Enter at the start of a paragraph, beside someone typing.** While Ben types at the end of the paragraph above, Ana's
  Enter is refused with "Ben is typing here". The owner accepted this on 2026-12-18, to be removed later. Related: words
  someone adds to the end of the paragraph above at the same moment land in the new empty paragraph; and at the very start
  of the first paragraph, words typed there at the same moment do too. No words are lost. Ways out:
  the new break goes before the paragraph's own break instead of after the last letter above; or a lock doesn't refuse an
  edit that only borders its words. Each touches the kernel or D3073. *Matters when* people trip over it. (#1105, #1077)
- **The very start of a text can't be held.** While Ana types in the first paragraph, Ben's Enter or letter at the very
  start isn't refused; both go in. It costs order, never words. Either a lock can hold the start, or this is written down
  as a decision, with a test of two inserts at the start at once. *Matters when* lock sessions are next touched. (#1089)
- **A very large paste is refused.** A step may be 4 MiB at most (D3163). composes could split such a paste, at the cost of
  several Ctrl+Z, or say clearly that it is too large. *Matters when* people paste whole books, or pictures in text. (#1096)
- **Screen readers and composed letters are not fully checked.** Nobody has tried the text with a screen reader while
  others type in it, and letters composed with dead keys or an input method are tested in Chromium only, not in Firefox.
  Home, End, up and down have no test in the composes window on a device.
  *Matters when* people other than us use claudia. (#1182, #1181)
- **Two undos that surprise.** Ctrl+Z right after creating a document undoes "New document": it deletes the first paragraph
  break. The creating step should never be on the undo stack, which is one check in `Stacks::of`; of an imported document it would take
  back the whole text, and D3240 says that an import is not undone. And typing over a selection
  takes two Ctrl+Z, one for the typing and one for the deleted words (D3126); Word needs one. That fix is in the keystroke
  grouping of `session.rs`; no format changes. *Matters when* undo becomes a story. (#1076, #1109)
- **What others wrote can go out of sight with somebody who is removed.** Two cases: words typed in the cells of a table that Ben
  inserted after his cut-off, and words typed in what only Ben's merge had brought in. They stay in the history, and are gone from
  everyone's text alike, but nobody is told. Words typed in or beside Ben's own words stay. *Matters when* somebody can be removed
  (#1231), and again when composes gets tables.
- **Nobody is told when the kernel had to choose.** It knows each case, but no window says it: two people set the same
  property at once and one value lost (`Register::losers`); a removal crossed someone's work and went to a branch; a step is
  hidden until a lock ends (`BranchView::pending`); typing left by a crash no longer fits the document's file and was left
  out, which only the log says (D3227). Open: when a crossing stops being listed, and which steps others made meanwhile, as
  `Replica::went_on` only says whether. Needs mocks. *Matters when* styles or objects can be changed by two people, or the
  first of these cases is seen by someone other than us. (#1033, #1102)
- **Offline work is never offered for merging.** When two people both wrote while apart, each stays on their own branch and is
  told so (D3180), but neither can merge. The owner's goal (2026-12-17): the window says that there is work Ben did while he
  was offline; Ana looks at it and merges all of it or a part; what Carol holds at that moment waits, the rest goes in at once
  (the kernel's side is #1101). A restored checkpoint is a branch too and needs the same offer. Needs a mock. With three or
  more devices, two of them can judge differently whether both wrote, since each pair compares only its own two states
  (D3182); that needs one rule, tested with three and four devices meeting in every order. *Matters when* merging becomes a
  story. (#1066, #1118)

- **Words of a Word file that lie in a part of their own.** The words of a chart, of a SmartArt drawing and of a whole document
  put in with `w:altChunk` do not come in; the import only names the thing (D3251). A SmartArt drawing has its words in two
  parts, of which one may count. *Matters when* people import such files, or with charts in texts. (#1236)
- **Numbers and marks of the look that carry meaning.** An imported "see 3.2" stays while the 3.2 in front of the line is gone, since it is
  no words in the file; struck words read like others, and 10² like 102. The report says only that the look is lost (D3252).
  *Matters when* lists and styles come in (E18.4), or a person is misled before that. (#1236)
- **Words of an OpenDocument text that lie in another part.** The words of a chart, and of a text or a table inside the file, do not come
  in; the thing is only named, as for Word (D3281). *Matters when* people import such files, or with charts in texts. (#1234)
- **Headers of pages that no paragraph uses.** An OpenDocument file can have kinds of pages that its text never comes to, and their headers
  are given like others, so a report may count a header that nobody ever saw. *Matters when* a person is puzzled by it. (#1234)
- **A Word file from LibreOffice loses "the look" of plain words.** LibreOffice repeats the style's spacing on each paragraph of a Word file it
  saves again, and the import takes that for a look: 42 of 274 files. claudia-odf compares with the style that nobody chose; claudia-docx
  does not. *Matters when* people import Word files that went through LibreOffice. (#1236)
- **A section that begins on a new page is not told of for Word files,** as a page break is (D3252, D3285). *Matters when* somebody misses
  the break. (#1236)
- **Fields that ask for words are "text that updates itself" in Word files** (`FILLIN`, `ASK`), and form fields in OpenDocument texts (D3285).
  *Matters when* the Word mapping is next touched. (#1236)
- **A new OpenDocument text was never opened in Word** (D3282). The export dialog offers OpenDocument now. The owner opens a few files in Word, with those
  for Word, before the export is offered to others. *Matters when* that happens. (#1235)
- **Most words of the import and the export dialog are missing in the test language** (`xx.json`), so a text that isn't translatable doesn't
  stand out there. *Matters when* somebody next checks the web UI in it. (#1233)
- **Rows and cells that stand for many.** `claudia-odf` says how many (`Row::times`), and an empty sheet has a row that stands for a million.
  Whoever reads ods files has to stop at the last one with something in it. *Matters when* E18.6 or a later story reads ods files.
- **Settings of a Word file are not read,** so nobody learns that it was protected against changes or was a mail merge (D3252).
  *Matters when* somebody misses it. (#1233)
- **Typing lags in a very long text.** In the largest that can be imported, 4 MB, a key is answered after about 0.26 s, and after 3 s on a busy
  computer; with 245 kB, about 100 pages, after 0.05 s (`doc/implementation-notes/e18-10-device.md`). The cost of an edit grows with
  the text. *Matters when* people import long texts. (#1233)
- **A panic's own message may quote a document.** Rust writes it to the standard error, where the log goes, before claudia catches the
  panic: for a file being read, and for every document host. A hook for the whole program could say where it happened, and not what.
  *Matters when* logs are sent to anybody. (#1233)
- **Room for the report of a workbook or of slides.** With all 22 kinds of losses, each gone and changed with the longest details, the record
  of an import takes 39 of the 64 KiB beside the text (D3248), and `recorded_losses.rs` reads no more than 64. *Matters when* the
  first story after composes adds its kinds.
- **Two names for importing.** The front page's button says "Open a File…", the menu "Import from Disk…" and the dialog "Import a file". The
  button opens no claudia file any more, so it could say "Import a File…". It needs the owner, as it is in the menu workbook's words.
  *Matters when* the front page is next touched. (#1233)
- **An exported Word file was never opened in Word.** LibreOffice is tried on every push. The owner opens a few files in Word before
  the export is offered to others. *Matters when* the first export is offered to a person. (#995)
- **Exported files are counted, not weighed.** Eight are held at most (D3256), which is little for texts. With pictures they can have 100 MB
  each. *Matters when* an exported file can hold pictures. (#1235)
- **A PDF's name is not made safe for a file.** The print preview saves it under the document's id; an export has `fileNameOf` for that.
  *Matters when* printing is built on protocol 4. (#995)
- **Paper and screen look different.** A text's one style gives no size and no spaces, so pages have 12 pt lines close together and no space between
  paragraphs, and the editor has 16.5 px lines far apart. Lines break at other words. The screen has only the Latin letters of Inter and takes others
  from the computer. *Matters when* File ▸ Print is connected on a device. (#1239)
- **A letter that one font lacks isn't taken from another.** It is a box with a note (D3291, which says what it takes). *Matters when* a device has a second
  font: Fraunces, for titles, has no Greek and no Cyrillic. (#1239)
- **Words from right to left would stand in the wrong order on paper.** The layout sets the words of a line from left to right. Today they are boxes with a note, as Inter
  has no Hebrew and no Arabic. *Matters when* a font with such letters is added. (#1239)
- **An unencrypted claudia file can't be exported from a text.** The old dialog offered it, no claudia device makes it, and the new one leaves it
  out. *Matters when* #1240 is built.

## Decided, not carried out yet

- **One call to begin a lock session.** The owner decided on 2026-12-19 that `begin_unclaimed_session` becomes a flag of
  `begin_session` (D3077). Nothing changes on screen. *Matters when* the kernel's lock sessions are next touched. (#1184)
- **Times are UTC.** Files, messages and logs already hold UTC, but the coding standards don't state the rule the owner asked
  for on 2026-12-18. *Matters when* the coding standards are next edited. (#1107)
- **Protocol 3 leaves the web UI.** `base-session.ts` (about 1,600 lines) and what hangs on it go once no window needs them.
  *Matters when* computes and creates move to protocol 4, or are switched off in the web UI until then. (#1138)
- **Only the files a person can open are offered.** When a document has several files, claudia tries the name and password
  on each, and lists only those that open; the others stay in the working folder (the owner, 2026-12-24). If one opens,
  there is no question; if none does, the usual message about name or password. All the tries count as one login. Drawn on
  the page "Several files" of `design/connection-indicator.penpot`. Passwords are checked
  since #1215, and since #1214 two files of a document can have different users, as when one is from before an invitation. *Matters
  when* people keep several files of a shared document. (#1212)
- **Restoring a checkpoint moves main.** The owner decided on 2026-12-20: people who are connected and restore a checkpoint
  stay together on main, which then matches the checkpoint; the work that came after it becomes a branch, and the window lets
  them name it. People who are apart each do the same on their own main, and can merge when they meet. The kernel does the
  opposite today: a restore starts a new branch, one for each person (D3036, D3057, decision 20 of the peer-to-peer design,
  the glossary's "Restore"). All of these change with it. *Matters when* checkpoints become a story. (#1038)
- **What applying a step passes over is recorded.** An insert after a character that isn't here, or whose ids are taken, and a
  delete of ids that aren't here change nothing, silently. In honest work this never happens, so each case means a bug or a
  dishonest device. Agreed on 2026-12-16: the replica records each one, with the step, the primitive and the reason; the host
  can read it, and it is made again when a document opens. Tests: every kind is recorded, and honest runs record nothing.
  D3044 stays undecided until this is built and the owner has seen its new text, which also points to D3042 and D3063.
  *Matters when* an app other than composes makes steps, or claudia connects to devices we don't run ourselves. (#1040)
- **"Span" gets its agreed names.** The glossary avoids the word. The owner chose on 2026-12-20: `dot_count` for the kernel's
  `Payload::span` (with the wording of D3041, D3044, D3050 and the handbook), and `StyledWords` for `Span` in
  `web/app/lib/notes-markdown.ts`. No bytes of a step change. *Matters when* either file is next touched. (#1125)

## To decide with the first feature that needs it

- **An object whose text is deleted.** Where a picture or table stands when the characters or paragraph around it are deleted,
  joined or brought back, the same on every device. The owner said on 2026-12-18 that it must not stay at a deleted
  character. What holds it needs a word other than "anchor". *Matters when* objects come into the text, E18.5. (#1111)
- **A reference whose heading is deleted.** What it shows when the heading is deleted, joined, made a plain paragraph or
  brought back, and whether it names the heading's paragraph or something else. It must not hang on a deleted character
  unseen (the owner, 2026-12-18). *Matters when* references are built, E18.4. (#1112)
- **A place that stays before what is typed at it.** Today what is typed at a place goes after it (D3123). *Matters when* a
  comment or a highlight needs an end that doesn't grow. It then needs rules before a deleted character, before a
  paragraph break and at the end of the text. (#1110)
- **How lists and holders merge.** This covers slides, layouts, stacked objects, reordered rows, groups and parent styles.
  D3047 and D3049 are agreed for now only (the owner, 2026-12-20). What is wrong with them:
  two people move one thing at once and the earlier move is lost, though decision 12 of the peer-to-peer design promises a
  branch; Ana puts group A into B while Ben puts B into A, and one of them ends up in no holder, perhaps leaving a slide
  empty; single moves to one spot can interleave; a position key names the opening that made it. Keys also grow: after
  10,000 appends the longest is 1.3 KB, and 35 KB when two devices keep inserting at one spot. The owner wants an established
  fractional key scheme in place of our midpoint rule, with the opening id still at the end: first three options with pros,
  cons and a recommendation, then the code, with the measured cases as tests and an answer on rebalancing. For loops,
  Kleppmann's move operation loses one of three moves where our patches lost two; the owner's concept paper on it is
  `tree-moves-concept.docx`, in `human/` beside this repository. It leaves open: whether holder and position move together, a position for
  each holder, how a log of moves is kept and folded, trees per branch, and pending steps stamped later. *Matters when* the
  first list or holder is stored in documents people keep, styles (E18.4) or objects (E18.5): changing it later means
  converting documents. (#1024, #1039, #1199)
- **What an app's parts are to the kernel.** Locks and removals work on ids. Each app must say which ids a style, an object, a
  slide or a block of paragraphs is when it is held (decision 23), and must remove it with `DeleteIds`, so that a removal that
  crosses someone's work is noticed; a property "exists = false" would need a footprint of its own. Work inside a thing, such
  as a cell in a table on a slide, must count as touching the thing around it. Tests: a removal and an edit at once, for each
  kind of part. *Matters when* styles or objects are built, E18.4 and E18.5. (#1035)
- **A removed thing that comes back while a lock is held.** Ana deletes a row while Ben's hidden step writes in it. The removal
  is held out at once (D3058), so everyone but Ben sees the row return for no visible reason, until the lock ends. Wanted:
  the removal applies until the lock ends, and is held out only then, if the step still crosses it. That amends "once
  crossed, always crossed" in D3058, needs the owner, and belongs in the convergence tests. Typing never causes it.
  *Matters when* rows, objects or list items can be deleted. (#1191)
- **Merging a branch in part.** A merge is one step and waits for every lock on what it touches. The owner's goal
  (2026-12-17): Anna merges all or a part of Ben's offline work; what Carol holds waits and follows by itself when her lock
  ends, the rest goes in at once. Needs a decision first: how the parts converge, and what undo and crossed removals make of
  them. Done when that example runs as a test with three replicas. *Matters when* merging becomes a story. (#1101)
- **How far back undo goes.** Today to the first thing a person ever did in the document; the Python version kept 200. The
  limit must be the same on every device, as each works the stacks out from the history, and a snapshot can't stay small without
  one. Also: Ana undoes one delete on two branches, and they are merged; one of the two undos is then on no stack, and redoing
  the other shows nothing. D3059 should say what is meant, with a test. *Matters when* undo becomes a story, or snapshots are
  built. (#1026)
- **Claims from a device whose clock is wrong.** Behind by more than the longest lock time, its locks never hold for others.
  Ahead, and its release lost, others are refused as "locked" with no mark to say why, about 40 s for a clock 30 s ahead;
  D3164 ends only the mark. All devices still end up the same. The owner wants a formal rule that every replica applies alike.
  `skewed-clocks.spec.ts` pins today's behaviour and changes with it. *Matters when* people other than us type together. (#1108)
- **Cells named by row and column.** A key names one thing, but a cell belongs to its row and its column, so it needs both ids.
  Footprints, undo checks and removals must know both: deleting a column crosses an edit in it as deleting a row does.
  *Matters when* the sheet is built, M7. (#1036)
- **Sets and counters.** D3021 and D3022 name them; the kernel has neither, as nothing needs them. Each needs a decision
  (whether an add or a remove wins; sums per opening), a footprint, an undo and convergence tests. *Matters when* a feature
  first needs one. (#1084)
- **Who may let go of somebody else's claim.** D3196 lets only an owner do it from E18.9 on. D3228 has whoever opens a copied file let go
  of the claims that came with it, and #1214 lets every confirmed user who may edit. *Matters when* releases are signed, E18.9. (#1214)
- **The slots of people who are out.** They stay in the document, so that the person can sign in, be told and copy their text. Nobody
  drops them later. *Matters when* people can be removed, #1231. (#1214)
- **Keys and the privacy model.** The post-quantum paper gives a person one lasting key for all documents (its decision 9). The
  owner decided on 2026-12-24: by default, each user gets new keys in each document, opened by their name and password there.
  Signing and encrypting with one's own personal key, such as a PGP key, is a feature of its own; the owner will describe it
  on the wiki. How the keys work is in D3194. *Matters when* the wiki describes the personal key. (#1080)
- **Post-quantum cryptography comes later.** The owner decided on 2026-12-24 that E18.9 uses only classic, established methods
  from a standard library, with Argon2 for passwords. What a password seals is not affected. What is sealed with a user's
  public key could be opened later by a quantum computer, if someone kept a copy: the new keys handed to the others when a
  person is removed, and recorded connections. So everything sealed carries a version from the start, and a newer method can
  be added without breaking old documents. The versions are in D3192. *Matters when* a Rust library combines both
  methods as the standards describe. The paper is `doc/transition/5-post-quantum.md`.
- **How strong passwords and one-time codes must be.** For now the rules stay as they were: a password has at least 8
  characters, with a capital letter, a small letter and a digit, and a one-time code is short. Whoever has the file can try
  passwords and codes on their own computer as often as they like. The owner has ideas and will write them on the wiki
  (2026-12-24); security should not annoy people. *Matters when* the wiki says more, and before claudia is released.
- **The protocol between devices, once encrypted.** It needs TLS 1.3 beneath the frames, a proof that the other device belongs
  to the document, presence and previews sealed with the document's keys, signed acknowledgements, and limits per known device.
  Today "not here" tells anyone whether a device has a document; that must stop. It is a new major version of the protocol
  (D3160). *Matters when* E18.9 is built. (#1093)
- **Devices behind different routers.** Plain TCP (D3160) works on one network. Between home networks it needs a relay, or QUIC,
  which helps to get through routers; only the module that reads and writes frames would change. *Matters when* devices find
  each other by their id, or through a relay. (#1092)
- **"Who is here" can blink as two devices connect.** Each dials the other, and the second connection may take the first one's place
  (D3161). When the first closes before the second has brought who is there, everybody on the other device leaves and joins again
  within a moment, as presence goes with its last connection (D3162, D3164). Seen in a test on 2026-12-29, in about 6 of 1000
  runs. *Matters when* somebody notices it, or an entry of who came and went is kept.
- **The encoding between devices.** Messages are `postcard` (D3165): small, but a new field needs a new version, and other
  languages need a `postcard` of their own. The owner wants to look at CBOR again, which is larger but describes itself.
  *Matters when* the protocol between devices gets its next major version, which E18.9 brings. (#1196)

## How it is built

- **Adding a command still takes several places.** In the document host every command but typing takes one way now (D3304), which so far takes
  only values of the whole document; `doc/implementation-notes/e18-10-page.md` says what a style or a slide has to add. Between the window's socket and
  the document host each method is still written by hand in three places, and many of the web's components still know protocol 3's
  session. *Matters when* the first story adds more than one or two commands, such as styles. (#1193, #1194)
- **The text and its version are read in two turns.** The window tries again when something changed in between, and loads the
  text anew after three tries. *Matters when* several people type in one document while someone opens it. (#1180)
- **Reading the text ends the typing going on.** After reloading a window, the next key starts a new line in the history and
  a new step to undo. *Matters when* undo becomes a story. (#1091)
- **Files are written safely by two copies of the same code**, in `claudia-document-file` and `claudia-server`. *Matters when*
  how files are written safely changes next: #1209 touched both, and left them as two. (#1097)
- **A window that comes back by itself does not say that the file was replaced.** When a file is replaced while claudia is
  stopped, or deleted and replaced within about two seconds while the person types, the open window shows the new file without
  a word. The window could compare what it had with what it is welcomed with. *Matters when* people put backups back while
  documents are open. (#1213)
- **A file replaced by another device's copy can hide a missing step.** claudia keeps the last step it had, and notices a file that
  lacks it, but not one that has it and lacks another. *Matters when* locks are pruned between devices, which trusts what each
  device said it has. (#1210)
- **A newer copy put in place of a file while its document has unfinished typing can hold somebody's words.** claudia cannot tell
  it from a crash then. A claim in it holds until who made it lets go. *Matters when* two people exchange files rather than
  connect their devices. (#1211)
- **A copy that stalls for more than ten seconds within a line is opened as it is**, and typing in it then cuts off its last,
  unfinished line. *Matters when* people copy long documents over slow networks. (#1210)
- **Five coding standards are not checked automatically yet** (`doc/coding-standards.md`, status Planned): no names or text in
  the logs (§6), translations (§11), accessibility and menus (§12), documents never damaged (§13) and speed (§14). *Matters
  when* a story touches one of them; the log test before people other than us use claudia.
- **The preview of someone's typing is sent whole with every key** (D3133). After a paste of 32,000 characters, each key sends
  about 32 KB to every window and device until the lock ends. The drawing may flicker, and the caret and selection have to
  survive each new set. Sending only what changed needs a change to protocol 4. The owner agreed to it for now and wants
  to look at it again with two people typing. *Matters when* two people try E18.3, or long pastes are slow. (#1190, #1197)
- **Character numbers above 32 bits** are cut off on the way to the window, so two characters could share an id. It takes
  about four billion characters typed in one opening. Either such a character is refused, or the protocol carries larger
  numbers. *Matters when* protocol 4 gets its next version. (#1141)
- **Some junk of the people part stays in the file.** What can never count is dropped as somebody signs in (D3360). But a record that names an epoch nobody here knows, or says that a later version made it, may still
  count one day, and so may a key slot that no record names. A place that can connect can send up to 4,096 such records and 1,024 slots (D3205). They keep out nobody whom a record names, once somebody is signed in; while the document is
  locked it passes honest ones over, an invitation too. *Matters when* only devices with a new enough access key can connect (#1226, part 5): then it is known whose device brought them. (#1226)
- **An editor can begin epochs without end.** Records signed by a user are kept however many there are (D3205), so an editor with a changed
  claudia can fill the file with them. Nobody uses an epoch whose keys they lack (D3264). D3360 keeps such epochs, as a
  device that is offline may use one. *Matters when* somebody can be removed (#1231): then an owner can stop it. (#1226)
- **Signing in to a long document holds up others for a moment.** Recovering what a crash left and listing the history run on the
  document host's own task, as every edit does, not on a thread for blocking work. *Matters when* a long document takes noticeably
  long to open.
- **Devices reach each other over IPv4 only.** Where a network has no IPv4, they don't, and Send Document… says that an IPv6
  address is none it uses. IPv6 addresses are often reached from the whole internet, so claudia didn't listen there while no
  device proved who it is. They do now (#1229): it could listen on both, and count strangers by /64, not by address. *Matters when*
  somebody's network has no IPv4. (#1216)
- **Who has many addresses can fill the hellos.** Only 8 devices may be in their hello, and one address pushes out only its own
  (D3213), but eight addresses with one connection each can still push out an honest device, which tries again. Each can also make
  this device begin TLS, about 1 ms of work, as often as it connects. A place could be let in first, but it proves who it is only once
  that work is done. *Matters when* claudia is used in networks of strangers. (#1216, #1229)
- **The first document sent to an address trusts who answers.** Somebody between the two devices at that moment could pass for each to the
  other (D3273). Comparing a few words on both screens would close it. Needs a mock. *Matters when* people send documents over networks they
  don't trust. (#1229)
- **Nobody is told that the other claudia is older.** A device with a claudia before 1.0 is refused and the log says so, but a place
  shows "not online", and a document sent to its address "not reached". The page could say that the other device needs a newer
  claudia. Needs words and a mock. *Matters when* people other than us update claudia at different times. (#1229)
- **The tests' faulty link names documents by their id.** `readable_link` finds a document's access key from its id. *Matters when* each
  epoch has an access key of its own, #1226: the tests then have to give it the keys. (#1229)
- **Catching up is slow on a slow disk.** Each step that comes is flushed to the disk on its own: 240 steps take 19 seconds where a
  flush takes 80 ms, and the document passes nothing on meanwhile. The steps that come together could be flushed together.
  *Matters when* people send long documents, or use claudia on old disks or USB sticks. (#1216)
- **A place that knows this device while this one doesn't.** It happens when claudia stops in the moment between accepting and
  naming the document. Its page says "not online", as after being removed: the two can't be told apart without telling whoever was
  removed (D3215). The next document sent either way heals it. Devices prove who they are now (#1229), so a place could be told more than a
  stranger, but the one that lacks the place takes the other for a stranger. *Matters when* it happens to somebody. (#1216, #1217)
- **A document waits for a place that no longer has it.** Ben deleted his copy of "Thesis", and his laptop stays Ana's place: her window
  goes on saying "Not connected to other devices", until she removes the place. The same after a backup of the file is put back
  (D3218). *Matters when* people delete shared documents. (#1246)
- **The front page's code for servers.** `server-list.ts` still bookmarks this page as a server of protocol 3 and opens a document
  of Mine that is on another one; `server-bookmarks.ts` still knows how to rename one. What `connectFailed` says is shown nowhere.
  *Matters when* protocol 3 leaves the web UI. (#1138)
- **Unused key slots hide nothing yet.** They are worked out from the first people record, which everybody with the file can read, and
  the file shows in which order slots came (D3194, D3203). They are also sent like the others, though D3194 says they are not
  (D3201). *Matters when* the people part is sealed, #1226.
- **The rarer two-device scenarios have no browser tests**: the rules tagged `@extended` in
  `doc/specs/p2p-cut/two-devices.feature`. *Matters when* locks or offline work are next touched. (#1065)
- **Trying two devices by hand is still work.** Two claudias on one machine take two terminals and five flags each; one script
  could start both and open both windows. And only Linux VMs are set up (`tests/vm`); a Windows 11 VM should join them, set
  up by a PowerShell script, with `cut` and `mend` working on it too. *Matters when* we next test by hand, or Windows and
  Linux devices together. (#1135, #1134)
- **Nothing tests claudia on macOS by itself.** CI almost never got a macOS runner, so it leaves macOS out; the gate and
  the device tests can be run there by hand. *Matters when* we give claudia to someone with a Mac.
- **Encryption in the kernel is a stand-in.** "Sealing" only puts a format byte before a step (D3025, D3052). M9 brings
  authenticated encryption behind the same `Store`, blob addresses that are the hash of the sealed bytes instead of whatever
  the caller says (D3054), and tests that changed or damaged bytes are refused. *Matters when* E18.9 is built. (#1031)
- **Redaction.** An owner removes what past steps contained, such as a password pasted a month ago, and what stays is that they
  happened. The owner put it in M9 on 2026-12-16. It needs a clear envelope for what a redacted step keeps, a replay that
  delivers it without applying it (D3042), and an answer for undo, which reads the content. *Matters when* the sealed format is
  designed, as it decides the split between envelope and content. (#1032)
- **Devices that don't play fair.** Replicas can come apart if a step names what its author had not seen, if a device sends two
  steps with one id, or if a step carries the greatest possible Lamport number, after which order falls to ids alone. A device
  can also fill its buffer share with steps that never become ready, again and again; ending that connection would change D3163
  and needs the owner. Each case is refused or shown harmless, with a test that plays the dishonest device. *Matters when*
  steps are signed, E18.9, and before claudia connects to strangers. (#1030)
- **Anyone can end anyone's lock.** The kernel takes a release from any author. Only who claimed it, or an owner of the document
  when that device is gone for good, should be able to; the rights check (D3038) is the place. *Matters when* roles are
  checked, E18.9. (#1034)
- **A false view that names steps nobody made** wins over every honest one until its maker is removed (D3269). An honest device needs
  a way to say that this view is false, such as a signed note naming it, which then never counts. *Matters when* views are
  sent to viewers, #1230.
- **Which pictures and tables there are is said by a list of ids, not by their place.** A picture of a removed user that somebody else moved
  keeps its place, so `Registers::ordered` still names it. Whoever reads objects by place must look in the list too, and whoever adds
  one must put its id in a list. *Matters when* composes gets pictures or tables.
- **Pruning old locks isn't safe between devices yet**, and none prunes. A newcomer that gets only the entries kept waits for
  ever for those pruned before them: it needs the floor too, taken in together with the entries (D3162), and today a floor that comes
  is passed over. And a device restored from an old backup can still hold a claim whose release the others have pruned; what it
  then writes there is hidden on that device only, and the replicas come apart without an error. It could take in the floor
  before it makes a step. In a sealed document each entry names the hash of the one before it (D3274), so the floor must hold the hash of the last
  one pruned of each opening. *Matters when* locks are pruned between devices. (#1029, #1094)

## To measure first

- **Every document is open all the time**, each with a connection of its own to each other device. With a few documents that
  costs nothing. *Matters when* someone keeps hundreds; measure before changing anything. (#1120, #1095)
- **Finding a character's paragraph walks back through the text.** The text's tree could count paragraph breaks and answer in
  a few steps; characters before the first break must still belong to its paragraph (D3073). *Matters when* styles (E18.4)
  or layout ask for it often, or long texts feel slow. (#1075)
- **Opening replays every step ever made.** Snapshots (D3035) would start from a saved state. One must also carry the undo
  stacks, the locks with their floor, and any log of moves; a replica opened from it must behave exactly like one that replayed
  everything, and a missing or old snapshot may only cost time. The limit on undo comes first. *Matters when* a long document
  opens slowly. (#1025)
- **Version vectors grow by 16 bytes with every opening that changes something**, and travel in every greeting between devices:
  about 160 KB after 10,000 openings. Openings that every device has in full could be folded into a floor, the same on every
  replica, while catch-up still sends exactly what is missing. *Matters when* a document is years old. (#1086)
- **Catching up reads the same steps again and again**: each part of 200 reads everything still lacking, so 10,000 steps are read
  about 50 times. The store needs a read that starts at a given point and stops after one part; a counting store would test it.
  *Matters when* devices are apart for long, or documents are long. (#1029)
- **An author's view is built anew at every read** while a step of theirs is hidden by a lock (D3075), from the whole history. It
  could be kept up to date, with a test that it always equals a fresh one. *Matters when* long documents are edited by
  several people, and before the load test. (#1122)
- **Other places the kernel keeps simple**, each with its likely fix: the buffer of waiting steps is searched after every
  delivery (index by id); lists and children scan all registers of a property (index by holder); each undo works its stack out
  anew (keep it, and redo it when a merge brings older steps); a branch view is rebuilt when a crossing or a lock changes it
  (deleted characters that know who deleted them, D3056); a merge walks its whole past; and the history and the in-memory store
  both hold every step. *Matters when* a benchmark or a person finds one slow. (#1037; see also the issue #1020)
- **Working out the epochs of a document with very many users.** Who counted is worked out anew for each epoch, so the time grows with the
  square of the number of changes (`doc/implementation-notes/e18-9-epochs.md`). *Matters when* a document has more than about 100 users.
  (#1226)
- **A document's file was damaged and claudia read it only up to a point.** The rest comes from another device, but what this device wrote and never sent is lost to its user, who isn't told. A copy of the
  damaged file is kept. Needs words and a mock. *Matters when* parts 2 to 4 of #1226 are merged. (#1226)
- **Two steps under one dot split a document.** An editor's changed claudia gives two devices different steps under one id; what follows them then waits on one device for good, and nobody is told. The owner agreed
  (2026-12-29) to a pull request of its own in which all devices settle on the same one (`doc/notes/e18-9-openings.md`). *Matters when* parts 2 to 4 of #1226 are merged, and before E18.9 ends. (#1226)
- **Signing in to a document of 100,000 changes takes 6 to 8 seconds,** and a first copy of it 14 (`doc/implementation-notes/e18-9-openings.md`). About half of that is the kernel, which needs more time for each step the more there
  are. *Matters when* a document has more than about 30,000 changes. (#1226)
