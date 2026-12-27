---
id: D3255
title: "The hello that creates a document can name the file it is made of, and the document host learns of no file"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: slice E (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3255 · The hello that creates a document can name the file it is made of, and the document host learns of no file

**The hello.** `import`, the token of D3254, goes with `create: true`; without it the hello is refused with `bad_request`. The
document has the name, the user and the password of that hello, and the text and import record that are held.

- **A mistyped password costs nothing.** The token is used up only once the document was made. Until then the same token can be
  named again.
- **One file, one document.** Of two hellos that name one token, the second waits for the first. It is refused when the first made
  the document, and has its chance when the first failed.
- **A token that is gone** is refused with `import_gone`, closing with 4400. Nothing was made. The window still has the file and can
  send it again by itself.
- **Cancel comes too late** once Import was pressed: a document that is being made is finished.

**One way to make a creating step.** `DocumentToCreate` has `start`: the primitives that the engine of the app made. A new text
starts with `ExchangeText::creating_step()` of no paragraphs, an import with that of the file's, and the import record's
registers after it (D3247). The document host adds the name (D3097) and makes the step. It knows no file, no format and no app.

**One place for formats.** `IMPORT_FORMATS` in `claudia-server` lists them: `ImportFormat::of::<WordFormat>()`. The app follows from
what the format reads a file into. The first format of another app also says, in the same file, how its pieces start a document
(`ImportedPiece`).

**What the history says.** "Created the document", under the name of who imported, which is true. That it was an import, and
what it lost, comes with Taiga #1238.

**Notes.** *Rejected:* a route that makes the document, as the password would then go another way than for every other document.
*Rejected:* the text in the hello: the page would hold and send back what claudia has already. *Rejected:* using the token up with the first
hello that names it. The import record is not taken from the hello, so that a page cannot say something else of the file than
what was read. Second opinion (Fable): agreed, asked for a token that cannot be guessed (128 random bits), and that a
stale one names nothing after a restart.

Workbooks over 4 MiB will need several steps (D3240): `ImportedPiece::start` then has to give more than one.

Agreed by the owner on 2026-12-27.
