# Open points

What we know is missing or could be better, and is no story yet. An agent reads this list at the start of every story and
brings the owner only the points that the story touches. Rules:

- One point is a few lines: what it is, and **when it matters**. The number is the Taiga task it came from.
- A point that a story takes up, or that is done, is deleted here in the same pull request.
- Bugs are not here: they are Taiga issues. What the owner decides to build is a story.

## What a person would notice

- **Undo and redo.** Ctrl+Z does nothing in the window yet; the device can already undo inside the typing going on. When a
  change can't be undone because someone changed the same thing later, undo skips it, and the window should say so and name
  what Ctrl+Z will undo next. *Matters when* undo becomes a story. (#1129, #1073)
- **The side panel beyond the history.** Chat between people, checkpoints and branches say "not in this build yet". Each is
  probably a story of its own. *Matters when* one of them is wanted. (#1147)
- **A full or failing disk.** The document closes until claudia is started again. It could stay on the screen, readable, and
  say why typing is refused. Needs a mock. *Matters when* people other than us keep real documents in claudia. (#1119)

## Decided, not carried out yet

- **One call to begin a lock session.** The owner decided on 2026-12-19 that `begin_unclaimed_session` becomes a flag of
  `begin_session` (D3077). Nothing changes on screen. *Matters when* the kernel's lock sessions are next touched. (#1184)
- **Times are UTC.** Files, messages and logs already hold UTC, but the coding standards don't state the rule the owner asked
  for on 2026-12-18. *Matters when* the coding standards are next edited. (#1107)
- **Protocol 3 leaves the web UI.** `base-session.ts` (about 1,600 lines) and what hangs on it go once no window needs them.
  *Matters when* computes and creates move to protocol 4, or are switched off in the web UI until then. (#1138)

## How it is built

- **Adding a command takes too many places.** Each method of protocol 4 is written by hand in four places on the device, and
  many of the web's components still know protocol 3's session. One route on each side would make every later feature
  smaller. *Matters when* the first story adds more than one or two commands, such as styles. (#1193, #1194)
- **The text and its version are read in two turns.** The window tries again when something changed in between, and loads the
  text anew after three tries. *Matters when* several people type in one document while someone opens it. (#1180)
- **Reading the text ends the typing going on.** After reloading a window, the next key starts a new line in the history and
  a new step to undo. *Matters when* undo becomes a story. (#1091)
- **Files are written safely by two copies of the same code**, in `claudia-document-file` and `claudia-server`. *Matters when*
  how files are written safely changes next: #1209 touched both, and left them as two. (#1097)
- **A file replaced on Windows can go unnoticed.** Before each write the store checks a claudia file's length and its end
  everywhere, but only on Linux and macOS that it is still the same file. *Matters when* #1213 tells a person that the file of
  an open document was replaced. (#1209)
- **A file replaced by another device's copy can hide a missing step.** claudia keeps the last step it had, and notices a file that
  lacks it, but not one that has it and lacks another. *Matters when* locks are pruned between devices, which trusts what each
  device said it has. (#1210)
- **A copy that stalls for more than ten seconds within a line is opened as it is**, and typing in it then cuts off its last,
  unfinished line. *Matters when* people copy long documents over slow networks. (#1210)
- **Five coding standards are not checked automatically yet** (`doc/coding-standards.md`, status Planned): no names or text in
  the logs (§6), translations (§11), accessibility and menus (§12), documents never damaged (§13) and speed (§14). *Matters
  when* a story touches one of them; the log test before people other than us use claudia.

## To measure first

- **Every document is open all the time**, each with a connection of its own to each other device. With a few documents that
  costs nothing. *Matters when* someone keeps hundreds; measure before changing anything. (#1120, #1095)
