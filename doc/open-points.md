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
- **Offline work is never offered for merging.** When two people both wrote while apart, each stays on their own branch and is
  told so (D3180), but neither can merge. The owner's goal (2026-12-17): the window says that there is work Ben did while he
  was offline; Ana looks at it and merges all of it or a part; what Carol holds at that moment waits, the rest goes in at once
  (the kernel's side is #1101). A restored checkpoint is a branch too and needs the same offer. Needs a mock. With three or
  more devices, two of them can judge differently whether both wrote, since each pair compares only its own two states
  (D3182); that needs one rule, tested with three and four devices meeting in every order. *Matters when* merging becomes a
  story. (#1066, #1118)

## Decided, not carried out yet

- **One call to begin a lock session.** The owner decided on 2026-12-19 that `begin_unclaimed_session` becomes a flag of
  `begin_session` (D3077). Nothing changes on screen. *Matters when* the kernel's lock sessions are next touched. (#1184)
- **Times are UTC.** Files, messages and logs already hold UTC, but the coding standards don't state the rule the owner asked
  for on 2026-12-18. *Matters when* the coding standards are next edited. (#1107)
- **Protocol 3 leaves the web UI.** `base-session.ts` (about 1,600 lines) and what hangs on it go once no window needs them.
  *Matters when* computes and creates move to protocol 4, or are switched off in the web UI until then. (#1138)
- **The example settings file** in D3085 lacks the section `[listener_for_devices]` (D3186). *Matters when* D3085 or the
  settings are next touched. (#1131)
- **Only the files a person can open are offered.** When a document has several files, claudia tries the name and password
  on each, and lists only those that open; the others stay in the working folder (the owner, 2026-12-24). If one opens,
  there is no question; if none does, the usual message about name or password. All the tries count as one login. Drawn on
  the page "Several files" of `design/connection-indicator.penpot`. *Matters when* passwords are checked, M9. (#1212)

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
- **A text without a paragraph break** reads as empty. In a composes text this never happens. Either such a text gets a
  read of its own, or every text gets a break. *Matters when* table cells (E18.4) or text boxes (E18.5) become texts of
  their own. (#1114)
- **Who may make a document's first step.** Every step is checked for its author's rights as it arrives (D3038), the creating
  step too. If that one were refused, the document would be dead on that replica. So the creating step must give its author the
  owner's role; the test `a_refused_creating_step_leaves_main_with_nothing_to_go_on_from` then changes. *Matters when* roles
  are checked, #1215. (#1072)
- **Names of people who are away.** A step carries only its author's id, and names travel only while someone is there, so the
  history can't name an author who is offline. The owner decided on 2026-12-17 that the document keeps the name each user
  chose, for all its readers. A name written into the history can't be taken out again (D3098). *Matters when* a document
  gets its list of users, #1214. (#1081)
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
- **How a first replica waits** (D3191, not agreed yet): a window waits 10 s for a document that isn't here, and the device
  goes on asking for it until claudia stops. *Matters when* #1216 is built, where Ana sends the document and Ben accepts it;
  much of D3191 may then go. (#1062)
- **The encoding between devices.** Messages are `postcard` (D3165): small, but a new field needs a new version, and other
  languages need a `postcard` of their own. The owner wants to look at CBOR again, which is larger but describes itself.
  *Matters when* the protocol between devices gets its next major version, which E18.9 brings. (#1196)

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
- **No fuzzer for what other devices send.** D3160 and the coding standards (§7) ask for one; so far only property tests feed
  random bytes to the reader of frames. Wanted: a `cargo-fuzz` target for `FrameReader`, run in CI for a fixed time, its corpus
  committed. *Matters when* the protocol between devices next changes, and at the latest before claudia listens on the network
  by default. (#1130)
- **Strangers can keep honest devices out.** Eight connections that never say hello fill the listener (D3186), and every refusal
  is logged, so a flood fills the log. *Matters when* claudia listens on the network by default, #1216. (#1131)
- **The rarer two-device scenarios have no browser tests**: the rules tagged `@extended` in
  `doc/specs/p2p-cut/two-devices.feature`. *Matters when* locks or offline work are next touched. (#1065)
- **Trying two devices by hand is still work.** Two claudias on one machine take two terminals and five flags each; one script
  could start both and open both windows. And only Linux VMs are set up (`tests/vm`); a Windows 11 VM should join them, set
  up by a PowerShell script, with `cut` and `mend` working on it too. *Matters when* we next test by hand, or Windows and
  Linux devices together. (#1135, #1134)
- **Nothing tests claudia on macOS by itself.** CI almost never got a macOS runner, so it leaves macOS out; the gate and
  the device tests can be run there by hand. *Matters when* we give claudia to someone with a Mac.

## To measure first

- **Every document is open all the time**, each with a connection of its own to each other device. With a few documents that
  costs nothing. *Matters when* someone keeps hundreds; measure before changing anything. (#1120, #1095)
- **Finding a character's paragraph walks back through the text.** The text's tree could count paragraph breaks and answer in
  a few steps; characters before the first break must still belong to its paragraph (D3073). *Matters when* styles (E18.4)
  or layout ask for it often, or long texts feel slow. (#1075)
