# Technical vocabulary

The words of the code for concepts that the glossary does not define: how the kernel and the other crates work
inside, which people using claudia never see. The glossary (`glossary.md`) is the language of the domain; this file
only adds to it. How to pick a name is in `coding-standards.md`, §5.

Each entry is a word and what it means. Where a glossary concept is close, a `_not_` line names it, so the two are
not taken for each other. A word that is a glossary concept is not repeated here: use the glossary's word.

A new word is added in the same patch that first uses it, and needs no approval. It must not be a glossary word used
for another concept.

## Ids and order

**Dot**
The id of one thing an opening made: the opening id and a counter that only grows in that opening. A step's id is the
dot of its first change; each character it inserts takes a dot of its own (D3024).

**Opening**
The time from when a user signs in to a document until it is locked or closed, or the program stops, a crash included (D3267). Undo
reaches back to the start of the opening (D3074).

**Locked**, **unlocked**
How a document stands before and after a user signs in: locked, it is only kept and passed on, unread, and nothing is made in it
(D3188, D3267). Unlocked, a replica reads it, in an opening of that user's.
_not_: lock (glossary), which holds words while somebody types.

**Opening id**
The random number that names one opening of a replica, drawn anew for every opening and never used again; part
of every dot (D3074).
_not_: author id, which stays the same across openings.

**Id series**
A character id's first part: the counters of one id series are handed out in order by one opening, whose opening id
it is, or by one lock session, `~k`, for provisional ids. `CharId = [series, counter]`; a client keeps the series
opaque and counts only within one (D3013, D3135).
_not_: run (glossary), a stretch of a paragraph written by one author.

**Lamport timestamp**
A number on every step, greater than that of each step it came after. It orders steps without a clock (D3043).

**Stamp**
A step's Lamport timestamp and its opening id together: the total order the kernel uses to settle concurrent changes.
"Greatest stamp" says nothing about which change was made later in real time.

**Parents**
The steps a step came directly after: the heads its device had seen when it was made (D3029).
_not_: holder (glossary), which is where an object is.

**Heads**
The steps of a branch that no later step on it came after.

**Creating step**
The first step of a document, which "New document" makes on one device: after nothing, named by its own id, which
names main on every replica and, in the kernel, the document. Every other replica starts empty and receives it first;
every other step comes after it (D3055).

**Version vector**
For each opening, the greatest counter seen from it: what a replica has, in one small value.

**Causal buffer**
Where a step waits until every step it came after is delivered: kept already, so only its id is in memory (D3265).
_not_: pending step (glossary), a step held back by a lock.

**Buffer share**
The steps one connection brought that wait for the one before them in their opening, counted for the connection that brought each first
(`BufferShares`, D3163, D3166). At 1,000 steps or 16 MiB of sealed bytes they are dropped and the connection is asked
anew.
_not_: share, alone.

**Over limit**
Said of a step or lock entry above a limit of D3163, 4 MiB sealed or 1,024 parents: never made (`OverLimit`). One that comes is
refused if it is too large, and kept but never delivered if it has too many parents (D3267).

**Step description**
What a step did, as its line in the history says it: the kind of change and, for typing and deleting, its step words
(`StepDescription`, D3109). A type, not a sentence: the window puts it into words.

**Step words**
The words a step typed or deleted, at most 40 characters from their start, and whether there were more (`StepWords`,
D3109).

**Held import**
What was read of a file the person picked, until a document is made of it or its page goes: what the document starts with, and
the token that names it in a hello (`HeldImport`, D3254). The file itself is not kept.
_not_: held words (`held` of protocol 4), which somebody types in.

**Import request**
The window's request that sends a picked file, kept until the document is there: letting go of it is Cancel (`ImportRequest`, D3254).
_not_: held import, which is what the device has of it.

**Office file format**
A file format that this build reads and writes, and of which app's documents: an entry of the one list for import and export
(`OfficeFileFormat`, D3255, D3256).
_not_: file format (`FileFormat`), which is one that claudia has a name for.

**App piece**
What the formats of an app read a file into and write one from, such as a text or a row (`AppPiece`): it says what a document made of
such pieces starts with, and how a document is cut into them.

**Document to export**
A document as one window shows it, as plain values, one kind for each app (`DocumentToExport`, D3258).

**Held export**
A file made for a window, until the window gives it up or closes, and the token that gives it out (`HeldExport`, D3256).
_not_: held words (`held` of protocol 4), which somebody types in.

**Import record**
What an import leaves in its document for everyone on it: the file's name, its file format and the losses, as registers of
the creating step (`ImportRecord`, D3247). What a version of claudia can read of one is a `RecordedImport`.

**History line**
A step's line in the history of a document: who, when and the step description (`HistoryLine`, D3119). A step gets it once
the branch of the device's author shows the step.

**Concurrent**
Said of two steps when neither came after the other: made at once, each without knowing the other.

**Keeper**
What keeps a document's steps and lock entries in its store as they came, without reading them (D3265).
_not_: replica (glossary), which reads and applies them.

**Replicated**
What a replica keeps of its document as delivered: the history with its causal buffer, the lock stream, the footprint
index and the branch views, kept in step with each other. Storing them is the keeper's: each is kept before it is
delivered (D3050, D3265).
_not_: replica (glossary), which is the whole of one document as one device keeps it, its store included.

## Content

**Merge primitive**
One of the few changes the kernel merges without knowing any app: insert into or delete from a sequence, set a
register, and the revives of undo. The app lowers each command into them (D3022).
_not_: command (glossary), which says what a person did, in the app's terms.

**Lowering**
Turning a command into merge primitives. The app does it; the kernel never reads the command.

**Exchange value**
A part of a document as a plain value, without ids, history or branches: what an import makes and an export takes
(`ExchangeParagraph`, D3241). The whole of a compose is an `ExchangeText`.
_not_: text chunk, whose characters have ids.

**Document piece**
What a document passes in between a file and claudia (`OfficeFormat::Piece`, D3241): a whole text, or one sheet or row of a
workbook. A `PieceReader` hands them out, a `PieceWriter` takes them.
_not_: piece, what the composes window draws a paragraph from.

**Text draft**
A text while an import reads it: its paragraphs so far, the one at hand, and what was lost (`TextDraft`). Text boxes and notes are
drafts of their own, put into the one they belong to.
_not_: branch or step (glossary); nobody sees a text draft, and none is kept.

**Words look**
How words look in an office file as far as it matters for what is lost of them: special or plain, hidden, in a font of signs (`WordsLook`).
_not_: word style (glossary), which is claudia's own.

**Open field**
A field of an office file whose end the import has not reached yet, inside others or not (`OpenFields`).

**Control words**
What a person reads in a field that a program draws over an OpenDocument text: what somebody typed, chose or ticked (`ReadInControl`, D3283).

**Twin corpus**
Texts that LibreOffice saved twice, as a Word file and as an OpenDocument text, to compare what claudia says of both.

**To let go**
To leave something of a file out on purpose, for one of a closed list of reasons (`LetGo`, D3253). What is not let go is mapped or
a loss (glossary).

**Loss report**
The losses (glossary) of one import or export, one line for each kind and effect, with how many there were (`LossReport`,
D3242).

**Loss spot**
Where in the document a loss was, such as the number of a paragraph (`LossSpot`, D3247).
_not_: place (glossary), a device where replicas are kept.

**Sequence**
An ordered list of characters (a text) or of ids (rows, columns), each named by its dot, that several people can
insert into and delete from at once.

**Sequence element**
One character or id of a sequence, with its dot and whether it is visible or a tombstone, as `Sequence::elements`
reads them in order (D3124).

**Named range**
Elements of one sequence that a merge primitive names by their dots: the one an insert goes after, or those a delete
or a revive changes (`NamedRange`). Every one must be created by a step in its step's parents' past, or by the step
itself (Taiga #1115).

**Step chunk**
Elements of a sequence, characters or ids, that one step inserted with consecutive dots, kept together while they are
all deleted or none is (`StepChunk`). An insert starts as one step chunk, which is split when typed into or partly
deleted.
_not_: run (glossary), a stretch of a paragraph written by one author.

**Text chunk**
In the text model (`claudia-composes`), the visible characters of a paragraph that stand together with consecutive dots
of one opening, which may come from several steps of it (`TextChunk`, D3124). Protocol 4 sends one under the same name:
its id series, the counter of its first character and its text (D3135).
_not_: run (glossary), a stretch of a paragraph written by one author: one opening has one author, but an author's
run may span several openings.

**Compose view**
The view (glossary) of a compose as a value and as bytes (`ComposeView`, D3269): the visible characters with their ids, the page setup, and its **view
source** (`ViewSource`), the steps, lock entries and people records its device knew.
_not_: branch view, which holds a whole branch, deleted characters with it.

**Text event batch**
Protocol 4's `text` event (`TextEventBatch`): one change of the text, its operations in the order they apply, and the
request that caused it, once (D3127).

**Provisional series**
A lock session's id series, `~k` (`ProvisionalSeries`): the series of the provisional ids only the typing window holds,
which `named` renames once (D3120).

**Error code**, **protocol error**
Why a request of protocol 4 failed (`ErrorCode`), and the error an answer that failed carries (`ProtocolError`): its
code, a message for people, and what else the code needs, such as who holds the words (D3128).

**Tombstone**
A deleted character or id that the sequence keeps, so that later inserts after it still find their place and an undo
can revive it.

**Paragraph break**
The character U+2029 at the start of a paragraph in a text's sequence; its dot is the paragraph's id (D3045).
_not_: marker (glossary), the bullet or number of a list item.

**Text anchor**
A place in a text between two characters that a view holds: the start of the text, or right after a character,
visible or deleted (`TextAnchor`, D3123). What the caret, a selection's ends, presence, a lock's ends and a typing
command's `after` hold on to, so that it stays between the same characters while others type. What holds an object in
text, or what a reference to a heading points at, is not a text anchor.
_not_: protocol 4's `Anchor` (D3008), which is a place in a text, a cell or a slide.

**Character range**
The characters of a text from one to another, both ends included, named by their character ids: what protocol 4 says
for a selection, a delete, words with a language, a proposal and a preview (`CharRange { from, to }`, D3008, D3136).
Protocol 4's fields that hold one are `char_range` and `char_ranges`.
_not_: the kernel's `DotRange`, consecutive dots of one opening; nor a named range (glossary), a block of cells.

**Register**
A slot for one value, named by a property and a thing, such as the colour of a paragraph. A set names the sets it
replaces; of those that stand, the one with the greatest stamp gives the value (D3048).

**Page setup**
What a document says of its pages, whatever its app: the size of the paper, how it lies, the margins, and whether they have numbers
(`PageSetup`, D3287). Always one that can be printed. Protocol 4 sends it under the same name.
_not_: page (glossary), one of the pieces of paper it is laid out on.

**Page in a file**
What a file of any format says of its pages, before it is known whether a document can have it (`PageInFile`, D3292).

**Number line**
What a header or a footer reads as, with a sign in place of each page number, by which one with nothing but the number is known (`NumberLine`,
D3293).

**Way of commands**
What every command but typing goes through in the document host, from the check of who may to telling everybody (`commands.rs`, D3304). What is
special about a command is its lowering.

**Loser**
A set of a register that stands beside the winning one because neither saw the other. It is kept until a set that
saw it replaces it, so its author can be told.

**Position key**
A value that places a thing in a list: a fraction between its neighbours' keys, with the opening id at the end so
two keys never tie (D3047).

**Footprint**
What a step uses and removes: the things it writes in or names, and the things it takes away. Two steps meet when one
removes what the other uses, or both set one register (D3030).

**Footprint index**
The footprint of every step a replica delivered, with the steps found by each thing they use or remove and each
register they set, and the steps each merge brings in. It finds the steps that may meet a footprint without a walk
through the history; whether they do is for whoever asks (D3030).

## Branches

**Branch view**
What a replica holds of one branch: its content and heads, kept up to date as steps arrive (D3056).

**Author branch view**
A branch as one author sees it (`AuthorBranchView`): its texts with the author's own steps hidden behind someone's
claim shown where the release will put them, and marked; everyone else's hidden, as on the branch (D3075).
_not_: branch view, which hides every hidden step from everyone, its author included.

**Hidden step**
A pending step (glossary) whose claim is not released yet, so that no replica applies it (`Pending::Hidden`, D3063).
_not_: a pending step already released, which counts as made after the release (`Pending::After`).

**Crossing**
A removal and the work it crossed: work made at once with a removal, in or on what the removal takes away. The
removal is held out of the branch and put on one of its own (D3058).

## Undo

**Undo unit**
What one Ctrl-Z reverses in the history: one step. A lock session's whole result is one step, so one unit.

**Undo stacks**
The undo and redo units of one author in one opening and on one branch, folded from the history, the same on every
replica (D3059, D3074).

**Revive**
To undo a delete: the deleted characters come back with their old dots.

**Refused** (of a unit)
A unit whose undo, or redo, would meet a step it had not seen: a colleague's work it would overwrite, or a unit above
it that is passed over and so still done (D3059, D3071).
_not_: a refused step (D3042), which the rights hook refused on receipt and which is no unit at all.

**Passed over**
A refused unit that Ctrl-Z goes past to undo the topmost unit allowed now. It stays on its stack, and the undo names it
(D3059's "skipped", D3071).

## Locks

**Claim**
The entry that starts a lock: who claims and which ids. Its parents, like a step's, say which branch it is on
(D3032).

**Cut-off**
From where on nothing of an author counts, as somebody took a right from them (`CutOff`, D3197, D3268): for each opening the part that
counts (`CountedPart`), and the openings begun knowing that they got the right back. It ends the claims they had not released.

**Release**
The entry that ends a claim.

**Claimant**
The author and opening that made a claim: the same author in a later opening is another claimant (D3074).
_not_: holder (glossary), which is where an object is.

**Lock stream**
The claims and releases of a document, in the order they came after one another; not part of the history.

**Lock session**
The time from a claim to its release while a person types, and what belongs to it: keystrokes go into the locked
text, not into steps; at the release its result becomes one step (D3028).

**Locked text**
The text inside a lock as the claimant has changed it so far: the characters it had, with their dots, and those
typed since. The others see it as the preview (glossary).

**Session unit**
What one Ctrl-Z undoes, or one redo brings back, while a lock session is live: a word, a series of deletes, or what
was typed before a pause, within the locked text. In the kernel's `Session`, a `SessionUnit`: the slot splices that
take the locked text to the state the unit names, made last to first (D3079).
_not_: undo unit, which is one step of the history; a lock session's whole result is one.

**Slot splice**
What a session unit keeps of one keystroke in the locked text: a run of the locked text's places, its slots in the
kernel's `Session`, gives way to other slots, and the cursor moves. Making one gives the slot splice that takes it
back (D3079). `SlotSplice` in the kernel.
_not_: slot (glossary), a part of a document that holds one style; step (glossary), what the history keeps.

**Provisional id**
The name the core gives a character typed in a live lock session, for the window that typed it only: a character id
in the session's own id series, `["~k", n]`. The core resolves it while the session lives; at the release the window
learns the dot it became (`named`) and renames it. A character typed and deleted again never gets a dot (D3120).
_not_: provisional layout (glossary), a layout a slide follows.

**Session stretch**
The visible characters of one text that a lock session holds: n words on each side of the caret, cut to the caret's
paragraph, so that it never holds a paragraph break (D3121). The session holds the character before it as well
(D3068). In the kernel's `Session`, whose own it is, the stretch.
_not_: styled words (glossary), a stretch of a paragraph that takes one word style.

**Caret**
Where a window types: right after a character, or at the start of the text. On the device it is a text anchor
(D3123), and the kernel's `Session` also counts it as the visible characters of its session stretch before it. In the
window it is a window anchor, which may name an unanswered character and moves off a character others deleted (D3131).
_not_: presence (glossary), where each user is, shown to the others.

**Local number**
The number a lock session gives a character typed in it, in the order typed, never twice in the session. It names the
character until the session ends, which tells the dot it became (D3120, D3126). The host makes the provisional id
from it.

**Session character**
A character as a lock session names it (`SessionChar`): by its dot, or, if typed in the session, by its local number
(D3126).

**Ended session**
What ending a lock session made (`EndedSession`): its result, if it changed anything, and the dot each local number
became (D3126).

**Text typing**
The typing of one device in one replica (`TextTyping`): at most one live lock session, and the lowering of each
`replace_text` command into it, into a new session, or into a step of its own (D3125).

**Step of its own**
An edit of a paragraph break, made as one step once the live session ended, never typed into a session (D3121).

**Session hand-over**
At the longest time: the session's result made while its claim still holds, a new session claiming the words around
the caret, then the old claim's release, so that others see no gap (D3120, D3076).
_not_: hand-over (glossary), an owner passing on ownership.

**Unclaimed session**
A lock session that claims nothing: while the device is apart, on its offline branch, started or not (D3120, D3077).

**Held characters**
What a live session holds: the character before its session stretch and every character from there to the last of
it, deleted ones included (D3068). An edit of another window that touches them is refused (D3102).

**Held words**
The held characters of a lock session as another window is shown them (`HeldWords`): the character before the session
stretch and the stretch's first and last, keyed by the session's number, and protocol 4's `held` item; the window that
types is never shown its own (D3120, D3107).
_not_: held characters, what the host refuses edits by, of which these are the window's picture.

**Window place**
Where one window is, as the device's other windows are shown it (`WindowPlace`): its caret, as its last `look` told it,
and its selection, as its last `presence` told it, by dots only; protocol 4's `people` item (D3107).
_not_: presence (glossary), where each user is, which window places are this device's part of; caret, the place a
window types at, of which this is the others' picture.

**Attempt**
A step about to be made, as its locks are checked where it is made: who makes it, when, on which branch, and what it
touches. A claim refuses an attempt it holds a part of (P2P design, decision 25).

## Storage

**Store**
Where a replica keeps its steps, blobs, lock stream and lock session, behind one interface; the kernel never does
I/O itself (D3035).

**Sealed step**
A step's bytes as the store keeps and peers exchange them. Until M9 sealing does nothing; from then on only the
document's users can read them (glossary: sealed).

**People record bytes**, **key slot bytes**
A people record or a key slot as the store keeps it and peers exchange it (`SealedPeopleRecord`, `SealedKeySlot`): its bytes
and their hash. The store and the kernel read neither (D3203).

**Founder**
Who made a document: its first owner, whom its first people record names (`Founder`, `People::founder`, D3205).

**Slot holder**
Who a key slot that opened says somebody is: their id, and the document's first people record (`SlotHolder`, D3206).

**Dropped key slot**
A key slot the store forgot for good, as a people record deleted it: its hash stays, so that no device brings it back (D3203).

**Blob**
Bytes too big for a step, such as a picture, kept once in the store and named by an address the caller gives.

**Snapshot**
A replica's content saved at a point, so that opening need not replay every step; a cache only.
_not_: checkpoint (glossary), which a person sets.

## The program

**Host**
The code above the kernel that drives it: in the first P2P cut, the `claudia` program. Never a name for a server
(D3080).
_not_: server (glossary), a device run as a shared service.

**Document host**
The task of the host that owns one open replica, its store with it: the only code that touches them (D3081). The code
always says "document host", never "host" alone, for the task.

**File in folder** (`FileInFolder`)
How a document's claudia file stands in the working folder, as last looked at, always exactly one of: ready, changing, undecided,
gone, or not here (D3225, D3229).

**Vouch**
A document host vouches for a file as it is when it opened it so, tried to, or wrote it so. A file nobody vouches for was changed,
or came, from outside claudia (D3225).

**Connection**
A connection between two devices, over which they pass each other the steps of their documents (D3080). A window's
`WebSocket` is called the window's, never "a connection" alone.
_not_: peer (glossary), which is the device at the other end.

**Data folder**
The folder a program keeps its settings and its documents' folders in, used by one program at a time (D3084).

**Attach**, **detach** (a window)
A window attaches to a document's document host with one request, answered with what the replica has, and is sent
every event from then on; it detaches when it closes, which drops only that window. The document host stays open
without windows, until the program stops (D3091).
_not_: leave (glossary), ending one's place in a document; merge (glossary), which avoids "join".

**Attached window**
A window's side of its attachment to a document host: its window id, the version vector it was told, and its channel
of window events, which closes when the window falls behind, the document host panics or its store fails, or the
program stops (D3091, D3093).

**Document id**
The id a document is known by (glossary, *Document*): its creating step's dot, written for folders and URLs as 16
lowercase hexadecimal digits of the opening, `-`, and the counter, one string for each dot (`DocumentId`, D3110).
_not_: opening id, which names one opening of a replica.

**Welcome**
What a document host tells a window as it attaches: main's text as the device's author reads it, the authors
present, the text locks, and whether the device is connected (D3113). The window turns it into protocol 4's welcome.

**Present author**
An author on a document now, as the welcome tells it: the author, the opening they work in and their windows on it
(D3113).
_not_: presence (glossary), where each user is in the document, shown to the others.

**Text lock**
A lock (glossary) on a text as the welcome tells it: a claim neither released nor lost, its author and the ids it
covers (D3113).

**Window id**
The number a document host gives a window when it attaches, never given twice by that document host.
_not_: opening id, which names an opening of a replica.

**Window request**
What a window asks of its document host, on the windows' channel, which the document host serves first (D3081,
D3092). One request on that channel is not a window's: the debug route's `DebugFingerprint` (D3101).
_not_: command (glossary), one change to a document's content, which a window request may carry.

**Connection request**
What a connection asks of its document host, on the connections' channel, served after the windows' (D3081, D3092).

**Window event**
What a document host sends an attached window, on the window's bounded channel; the window turns it into protocol 4
(D3081).

**Typing window**
The window a device's live lock session belongs to: the one that typed last (D3120, D3102). Another window's edit
elsewhere takes the lock over: the typing window's session ends, and the other window becomes the typing window.

**Provisional id door**
Where the document host resolves every character a window names, before anything else (`ProvisionalIdDoor`): a real
id, or a provisional id of the live session or of an ended one of the same window (D3120, D3103).

**Shown text**
The text one window holds, as the document host keeps it for that window (`ShownText`, the design skeleton's Q4): its
paragraphs in order, each break before its characters, named as the window names them, real or provisional ids. After
each request the host compares it with what the window should show; the differences are the window's text event.
_not_: the text model's paragraphs (`claudia-composes`), which hold real ids only.

**Shown chunk**
Consecutive characters of one id series in a shown text (`ShownChunk`): its first character's id, real or provisional,
and its characters. Protocol 4 sends one as a `TextChunk`.
_not_: text chunk, the text model's, whose characters always have real ids, dots of one opening.

**Shown text operation**
One operation of a window's text event (`ShownTextOperation`): characters put in after a character the window holds, a
paragraph break put in, or ranges of characters deleted (D3011, D3127).

**Live text**
What the live session's window should show of it (`LiveText`): the character before the stretch, the stretch's kept
characters, and its locked text in order, each character as the window names it (D3075, D3120).

**Typing preview**
What a window is shown of a lock session it does not type in (`TypingPreview`, protocol 4's `Preview`): the session's
text in place of its stretch's kept characters, right after the character before them, and where its caret stands in
it (D3120, D3133). The preview (glossary) as one window is sent it; a window is sent all of its typing previews as one
set, `WindowEvent::Previews`.
_not_: layout preview, the web's preview of a layout change.

**Preview id**
What names a typing preview while it lasts (`PreviewId`): this device's lock session `~k`, or another device's claim
(Taiga #1061). Protocol 4 sends it as an opaque string (D3133).

**Request token**
How the document host names a window's request (`RequestToken`): protocol 4's request id as its JSON text, so that `7`
and `"7"` stay apart; echoed as the cause of the text event the request made (D3011).

**Host time**
The time a document host's core is told with each request (`HostNow`): the wall clock in whole seconds, as the kernel
takes it; the core reads no clock (D3081, D3102).

**Host output**
What one command to a document host gave (`HostOutput`): each window's events and each connection's events, in order
(D3094); until Taiga #1060, also a record of the steps and lock entries this device made, in the order made (D3102).

**Clean close**
The end of an opening in which no write to the store failed and every claim it made has a release; only a clean close
takes the opening off the list of openings not closed cleanly (D3074, D3090).

**Crash recovery**
What a document host does as it opens, before it serves anything (`Replica::recover`): it ends the lock session a
crash left saved, as a step of the new opening, releases every claim of the openings not closed cleanly, and takes
them off the list (D3074, D3095).
_not_: recovery key, the glossary's key that opens a sealed document.

**Debug route**
The routes under `/debug` the program serves only when started with `--debug`: each open document's fingerprint, for
the end-to-end tests (D3101).

**Window socket**
A window's `WebSocket` to its own device, on protocol 4 (`WindowSocket`): the hello, then requests and events. Its
close codes are protocol 3's (D3005, D3116).
_not_: connection, which is between two devices.

**Device link**
A window's link to its own device, kept open (`DeviceLink`): the first connect, and after a loss connecting again by
itself, with the window's status (D3116).
_not_: connection, which is between two devices.

**Feature module**
One part of the web's protocol 4 session, with one job and its own part of the window's state, told every welcome
with its window socket (`WindowFeature`): people, other devices, and later the text view (D3117).

**Text view**
The feature module of a composes window that holds its text and types in it (`TextView`, Taiga #1055): the window
text, the queue of edits not answered yet, the caret and the selection, `replace_text` and `look` out, `text` and
`named` in (D3120, D3132).

**Window text**
The text a composes window holds, as protocol 4 gives it: paragraphs of text chunks with character ids, real or
provisional, kept by `text` and renamed by `named` (`WindowParagraph`, `WindowCharacter`). It holds no tombstones and
no edit not answered yet.
_not_: shown text, the document host's copy of what the window holds.

**Unanswered edit**
An edit the window has drawn but the device has not answered yet (`UnansweredEdit`): protocol 4's `replace_text`, its
places possibly unanswered characters of the edits before it. The window keeps them in order, one on its way at a time
(D3120).

**Unanswered character**
A character an unanswered edit typed, named by its edit and its place in that edit's text until the answer gives it an
id (`UnansweredCharacter`): never an id the window guessed (D3120).
_not_: provisional id, which the core gives.

**Window anchor**
A place in a composes window's drawn text: right after a character, by its id or as an unanswered character, or the
head of the text (`WindowAnchor`). The caret, the selection's other end and an unanswered edit's places are window
anchors.
_not_: text anchor, the text model's, which names real characters only and stays at a tombstone (D3123, D3131).

**Piece**, **paragraph pieces**
What the composes window draws one paragraph from (`Piece`, `ParagraphPieces`): stretches of its characters drawn alike,
selected or not, held or in someone else's selection, the caret and others' carets, each with the number of drawn
characters before it, so that a click is turned back into a place; and a preview's text, in place of the characters it
replaces.
_not_: text chunk, consecutive ids of one id series; nor run (glossary).

**Window mark**, **mark user**
What a composes window draws over its text of the others (`WindowMarks`, D3134): held words, previews (glossary),
carets and selections, placed by drawn characters; each by a mark user (`MarkUser`), a user (glossary) or this device's
own other window. Read from what the device sent by `markSourcesOf`.
_not_: a word style (glossary), which changes how words look in the document; nor holder (glossary), where an object
is; nor person (glossary), the human behind users.

**Step note**
A note in a composes window on a pending step (glossary) of its own or of someone it waited for (`StepNote`, kept by the
feature module `PendingSteps`): while it waits, and for a few seconds once it went in (D3134).

**Drawn text**
What a composes window draws: the window text with every unanswered edit applied on top, in order (`DrawnCharacter`,
`DrawnParagraph`, D3120).

**Out of step**
A window text and the device's events no longer fit together: an operation names a character the window does not
hold, or an answer is not what its edit typed (`OutOfStep`). The window then asks for the text again (D3132).

**Also-wrote note**
What a window shows when someone else also wrote while the devices were apart, so that both works stay branches: from
protocol 4's `offline_branch` about the other's branch, named by its label (the owner's Q7, 2026-12-18).

**Main fingerprint**
Main of one document as a device holds it: its heads, its pending steps and crossings, every text and id list that
is not empty and every register set; equal on two devices exactly when their mains are (D3100).
_not_: main (glossary) itself.

**Own font**
A font that claudia brings along as a file of its web build, to print with on a device (`own-fonts.json`, D3290).
_not_: kept font, which is in a document; stand-in font, which a document is shown in for want of another.

**Print assets**
What pages are laid out with besides the document: the shaping engine and the fonts, on a device claudia's own (`PrintAssets`).

**Missing sign**
What a person sees as one sign (a letter with its accents, an emoji of several characters) and the font has no glyph for: a box on the page, named in a
note (`drawMissingSigns`, D3291).
_not_: missing font.

## Tests

**Harness device**
One `claudia` program an end-to-end test starts, with its data folder, port and log, which it stops, kills and starts
again (Taiga #1049).
_not_: device (glossary): a harness device is the test's handle on one.

**Device fingerprint**
What one device shows of one document for the tests: its main fingerprint, compared across devices, and its author's
place, compared device by device (D3100).

**Harness window**
A browser page an end-to-end test opens on a harness device, with what its console said and what it was answered.
_not_: window, the web client's own word for a window on a document.

**Seed document**
A document's file in `tests/fixtures/documents/`, which a test puts into a harness device's data folder before it
starts.

**Scripted device**
The web tests' stand-in for a device's window socket (`web/tests/protocol-4/scripted-device.ts`): it records what the
window sends, and a test answers, refuses, pushes events and closes, frame by frame (D3117).
_not_: harness device, a real `claudia` program.

**VM device**
The `claudia` program in one of the two VMs of `tests/vm/`, as a test on the host reaches its page through an SSH
tunnel (`tests/e2e/devices/harness/vms.ts`, Taiga #1106). The VM's service starts and stops it, never the test.
_not_: harness device, which the test itself starts, stops and kills.

## Between devices

**Peer protocol**
How two devices talk over a connection: the preamble, then frames, each holding one message; versioned apart from
protocol 4 and from the step format (D3160).

**Preamble**
What each end sends first inside TLS, before any frame: `claudia` and the version (D3160, D3272).

**Connection secret**
What TLS gives the two ends of one connection, and nobody else: document tags are made with it (`ConnectionSecret`, D3187).

**Proved id**
A device's id as worked out from the key it showed and proved to have in TLS (D3187). No message says an id.

**Document tag**
What names a document on one connection to whoever has it too, and tells others nothing (`DocumentTag`, D3187, D3202). Each end
says another.
_not_: tag (of a document in a list), a word people put on their documents.

**Access key**
The key a document's tags are made with. It opens nothing (`AccessKey`, D3187).

**Place connection**
A connection between two devices that carries no document: it says who is there, carries offers, and finds the common documents
(D3202).

**Offer**
One device's question to another whether its person wants a document: its name, app and size, under a random number of its own
(`Offer`, `OfferId`, D3202).

**Place link**
The place connection to a device that counts, of the two there may be when both dialled, as the places keep it (`PlaceLink`,
D3212).
_not_: device link, a window's link to its own device.

**Online** (of a place)
Connected, and the other device showed that this one is a place of its own (D3215).
_not_: reachable, connected (which a stranger is too).

**Stranger**
A device that is no place of this one. It may offer a document, and learns nothing but this device's name and id (D3213).

**Made, taken back, given up**
An offer is *made* when it is sent on a connection, for the first time or again; *taken back* by the person who made it; and
*given up* when the two devices had no connection for ten seconds (D3212).

**Device hello**
The first frame of a place connection: the device's id, name and port (`DeviceHello`, D3202).

**People have**
The message that says which people records and key slots an end has (`PeopleHave`, D3203).
_not_: have message, which is about steps and lock entries.

**Frame**
A message on a connection between devices: its length, the byte naming its kind, then the message (D3160).

**Program run id**
The random number the program draws for each document once per run, kept nowhere; a connection's hello carries it, so
that an end can tell it reached itself, or which of two connections to keep when two devices dialled each other
(`ProgramRunId`, D3161, D3135).
_not_: opening id, which names one opening of a replica and appears in its dots.

**Replica id**
A random number per device and document that names a replica in its acknowledgements, kept in the document's folder
beside `document.jsonl`, never in it, so that it stays behind when the file travels (D3162).
_not_: author id, which names an author; opening id, which changes at every opening.

**Catch-up**
What one end of a connection sends when it learns what the other has: the steps and lock entries it lacks, and then
that it is done (D3162).

**Have message**
The message in which an end tells what it has stored and delivered: its step version vector and its lock version
vector (`Have`, D3162). Sent after the hello, after each part of catch-up is taken in, and to ask anew. The two **first
have messages** of a connection, one from each end, are what each held when they met (`FirstHaves`, Taiga #1063).
_not_: have, alone, where the verb could be read.

**Kept connection**
The one connection a program keeps for a document to another program run; of two, the other closes "twice" (D3161,
`KeptConnections`).

**Catch-up part**
The steps of one frame of catch-up: at most 64 KiB or 200 steps, or one larger step alone, one part per have message
(`CatchUpPart`, D3162). With the last part a connection is subscribed to live steps.

**Caught up**
The message an end sends once it sent all the other lacked; live steps follow (D3162).

**Ask anew**
To send a have message again outside the order of catch-up, so that the other end's catch-up sends what is still
lacking (D3162): after a buffer share was dropped (`ConnectionEvent::AskAnew`, D3166), and when what a connection
brought has waited in the buffer a while, again while it waits (D3162, Taiga #1201).

**Live steps**
The steps a document host delivers once a connection is caught up, made on the device or received from any other
connection, passed on to every connection subscribed but those that brought them (D3162 as proposed to amend, D3166).

**Connection key**
The number a document host gives a connection when it attaches, never given twice by that document host
(`ConnectionKey`).
_not_: program run id, which names the other end's program for a document.

**Connection event**
What a document host sends a connection, on the connection's bounded channel: steps delivered, to pass on
(`ConnectionEvent`).

**Awaiting first replica**
A first replica's document host before the document's creating step came from another device: it has no folder, store
or replica, answers connections as a replica that holds nothing, and lets its windows wait (`Awaiting`, Taiga #1062,
D3190).

**Dialler**
The task that keeps one connection open, dialling again when it closes (D3164): the place connection to one place, the
connection to the device of one offer, or the one that carries a document a connected place has too (D3212).

**Listener for devices**
The listener other devices connect to, at port 8766 of every IPv4 address of the computer, unless the settings file turns it
off or the command line names an address with `--listen` (D3212).
_not_: the browser's port, where windows connect.

**Caps on the listener for devices**
How many connections the listener for devices holds at once: open, and of those still **in their hello**, from being
taken until the hellos are done (`ListenerCaps`, D3186). One over the first is refused "limit"; one over the second takes the
place of the one longest in its hello (D3213). Each connection
takes a unit of **room** under each cap, which it gives back as it leaves its hello and as it closes (`Admissions`).

## Keys

**Locator**
The part of a key slot by which a name and a secret find it, made from both; it says nothing of whose slot it is (D3194, D3201).

**Password cost**
What Argon2id asks for one try of a password: memory, passes and lanes (`PasswordCost`, D3192). It stands in every key slot.

**Document salt**
What makes one name and password give other keys in every document; worked out from the document's id (`DocumentSalt`, D3201).

**Signing key pair**, **receiving key pair**
A user's two key pairs in a document: one to sign with, one to receive keys with (`SigningKeyPair`, `ReceivingKeyPair`, D3194).

**Recogniser**
What knows a name and a password again that opened a slot in this run of the program, without Argon2id (`Recogniser`, D3206).

**Compared name**
A name as two are compared: without space around it, case, or how it was typed (`compared_name`, D3192).

**Epoch**
The keys of a document's four parts from one people record on, which begins it (`EpochKeys`, D3193). It is named by that record's id.

**Key holder**
Whoever the keys of an epoch are sealed for: a user, an open invitation or the recovery key (`KeyHolder`, D3193).
_not_: holder (glossary), what an object is at.

**Shared epoch**
An epoch whose keys were sealed later for key holders who lacked them (`EpochShared`, D3264).
_not_: shared document.

**Epoch entry**
What gives one key holder the keys of an epoch (D3263). All look alike, and unused ones stand among them.

**Object key**
The key that seals objects of one kind in one opening, or one record; derived from a part's key, which seals nothing itself (`ObjectKey`,
D3192).
_not_: a thing's key among registers, nor an object (glossary) on a page.

**Opening key**
The key pair of one opening, from which its id is made, and which signs what the opening makes; only ever in memory (`OpeningKey`, D3196).

**Secure connection**
A connection to a device that has proved its id by TLS (`SecureConnection`, D3187).

## Office files

The words of `claudia-office-package`, which knows no format (D3241).

**Package part**
One file inside an office file, which is a zip: `word/document.xml`, a picture (`PackagePart`).
_not_: part (glossary), a sealed part of a document.

**Read limits**
How much of a file is read before it is refused, and the signal that stops reading (`ReadLimits`, `StopSignal`).

**Declared type**
A Rust type for what an XML element holds, declared once for reading and writing (`xml_type!`, D3244).

**Unread**
What a reader did not know, kept whole in the value it was found in (`Unread`, D3242). Whether it is a loss is for the
mapping to say.
_not_: loss (glossary), which a person is told.

**File position**
Where in an office file something stands: the package part, and the elements around it (`FilePosition`).
_not_: place (glossary), a device; position key, which orders sequences in the kernel.

**Streamed item**
A child that repeats without end, handed out one after the other (`Streaming`, D3245).

**Conservation check**
The test that what was read and what is unread is together everything a package part holds; what is not the same is a
finding (`conservation`, D3246).

**Followed relationship**
A relationship between two parts of an OOXML file that somebody asked for, and so answers for (`OoxmlFile::follow`, D3250).
Any other is unread.

**Alternate content**
The same thing in a file in several forms, for newer and older programs, of which one counts (`AlternateContent`, D3250).

**Shown words**
The words of a Word or an OpenDocument text that a person sees, as opposed to all characters that stand in it (`ShownWords`,
D3251, D3281).

**OpenDocument kind**
What an OpenDocument file is: a text, a table, a presentation, … (`OdfKind`, D3280).
_not_: office file format, which tells odt from docx.

**Flat file**
An OpenDocument file saved as a single XML file, and not as a package (`OpenError::Flat`, D3280). The protocol says `single_xml_file` where another
format would help (D3286).

**Beside the content**
Macros, signatures and earlier versions of an OpenDocument file: counted, never read (`BesideTheContent`, D3280).

**Deleted range**
Words that stand in an OpenDocument text between two marks of a tracked deletion, both in the same text (`DeletedRanges`, D3281).

**Frame form**
One of several things in a frame that show the same, such as a chart and the picture of it (`FrameItem`, D3281).

**Plain look**
How a paragraph of an OpenDocument text looks for which nobody chose anything (`StyleRules`, D3281).
