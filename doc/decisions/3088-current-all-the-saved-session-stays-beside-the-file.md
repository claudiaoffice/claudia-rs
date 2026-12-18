---
id: D3088
title: "The saved session is kept beside the document's file, never in it"
status: current
applies-to: all
date: 2026-12-17
round: "E18.2 Server shell: a document is one file (#1098)"
supersedes: []
superseded-by: []
---

# D3088 · The saved session is kept beside the document's file, never in it

`JsonLinesStore` (D3087) is opened with two paths: the document's file, and the file of the saved session beside it.
`save_session` writes the session file atomically (a temporary file, flushed, renamed, the folder flushed), as
`{"claudia":2,"kind":"saved-session","b":"<base64>"}`; `clear_session` deletes it. The `Store` trait and the kernel are
unchanged. In the program the session file sits in the document's folder with the author id and the list of openings
not closed cleanly (D3086): what belongs to one device's openings, not to the document.

**Notes.** *Example.* Ana types "the price is 4" in a lock session, and her program crashes. She mails the document's
file to Ben. With the session beside the file, her unfinished words never leave her machine: Ben's program finds no
saved session and publishes nothing, and Ana's program recovers them once, when it starts again. With the session in
the file, Ben's program would publish them as a step and release her claim, and Ana's would publish them again, so
the text would appear twice (Taiga #1085); a guard would have to check the session's opening against the program's
list, which brings #1085 into the first P2P cut; and every save would be a dead line in the file, so typing alone
would make it grow. Removing the session on export does not help a file copied by the system or mailed as it is.
*Cheapest to reverse:* moving the session into the file later is a new record type; taking it out later would leave
files that carry sessions, and unfinished typing already sent. *Cost:* "one file" is the document; the program's
files for this device stay beside it. *Left open:* a file restored from a backup alone, without its session file,
can meet a session that names a claim and characters it lacks; Fable proposes setting such a session aside, which
needs the kernel (a Taiga item). Also open, in every option: a copied file carries its author's unreleased claim, and
on the replica opened from the copied file steps in that stretch stay hidden (D3063) until the release arrives. Second opinion (Fable), which chose
this option. Agreed with the owner on 2026-12-17 (Taiga #1098). Amended 2026-12-18, wording only, with the owner's
agreement.
