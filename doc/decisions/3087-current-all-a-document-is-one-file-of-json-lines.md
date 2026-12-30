---
id: D3087
title: "A document's store is one file of JSON Lines, appended to, each line checked by a CRC"
status: current
applies-to: all
date: 2026-12-17
round: "E18.2 Server shell: a document is one file (#1098)"
supersedes: []
superseded-by: []
---

# D3087 · A document's store is one file of JSON Lines, appended to, each line checked by a CRC

The unencrypted store, `JsonLinesStore` in `claudia-document-file`, keeps a document's steps, lock stream, pruning
floor and blobs in one file of JSON Lines, readable with `jq`; it takes the place of `PlainFileStore`, which is
removed. The saved session is not in the file (D3088). Steps and lock entries stay sealed bytes (`postcard`, D3052),
in base64: `jq` shows the file's structure, not a step's content.

**The lines.** The first line names the format: `{"claudia":2,"kind":"document-store"}`, and nothing that differs
between copies of a file (no replica, author or opening id, D3074). Every other line is one record, an object whose
first field `t` names its type, and which ends in `,"crc":"<8 hex digits>"}` and a line feed: the CRC-32C of the
line's bytes before `,"crc"`.

```text
{"t":"step","id":{"o":"<16 hex>","n":<counter>},"b":"<base64>","crc":"…"}
{"t":"lock","id":{"o":"<16 hex>","n":<counter>},"b":"<base64>","crc":"…"}
{"t":"prune","ids":[{"o":…,"n":…},…],"floor":"<base64>","crc":"…"}
{"t":"blob","address":"<64 hex>","b":"<base64>","crc":"…"}
```

An opening id is 16 hexadecimal digits, as D3086 writes ids; a counter is a JSON number. A prune is one line, so it
happens whole or not at all; it forgets the entries it names that come before it. Base64 is the standard alphabet
with padding. A type, a field or a value this version does not know is refused, never skipped.

**Appending.** One write of the whole line at the end the store vouches for, then a flush (`sync_data`), before the
store returns: the cost of an append is that of its line, whatever the history's length. The store remembers how long
the file is that it vouches for; a write that failed part way is cut off before the next write, and the next append
takes its place. A flush that failed makes the store cut its line off, if it can, and refuse every later write, as a
flush retried may report success without the data; the file is opened again only after the program restarts, as the
line may still be in the system's cache alone.

**Opening.** The first line is read first: a newer format is refused, and nothing in the file or beside it is changed.
Then every line is read once; ids, offsets and lengths stay in memory, and a step or blob is read from the disk when
asked for, its CRC checked again. A line is kept when it ends in a line feed and its CRC is right. A bad last line is
a torn tail, which only a crash during an append leaves, one line at the most, as each line was flushed before the
next: it is passed over, and cut off at the next write, not at opening, unless a compaction at opening leaves it out.
A bad line with any line after it, a bad first line or an empty file is damage: refused, never repaired. So is a step
or blob kept twice. While a store has the file open, a second store on it is refused, as each would cut off the
other's lines: in this program; other programs are kept out by the data folder's lock (D3084).

**Compaction.** Lines of pruned lock entries, and prunes a later prune replaced, are dead. At opening, when they pass 1
MiB and a quarter of the file, the live lines are copied byte for byte, in order, to `<file>.tmp`, which is flushed and
renamed over the file, and the folder flushed. A failure before the rename leaves the old file, which opens as before;
once renamed and the folder flushed, the file is opened anew. If the folder cannot be flushed, opening fails, as a
power cut could bring the old file back without what a store on the new one wrote; a `.tmp` that a crash left is deleted once the first line was read. Steps and
blobs are never dead (coding standards §13).

**Creating.** The first line is written atomically (a temporary file, flushed, renamed, the folder flushed), so a file
without it never exists.

**Notes.** *Why one file:* a document can then be mailed or copied as one file before M9's encrypted document file
(#1082); the owner asked for JSON Lines on 2026-12-17 (Taiga #1098). One JSON document was rejected, as it cannot be
appended to. *Why a CRC:* valid JSON does not catch a changed base64 character, which can still unseal to a wrong
step. A CRC is no cryptography (D3054). The CRC with the cut-off torn tail is the transaction of coding standards §13;
cutting a tail of the same format is not the rewrite §4 forbids. The cost: the file is readable with `jq`, not
editable by hand, as an editor's save breaks the CRCs, and bit rot in the last line looks like a torn tail, so an
acknowledged last record can be lost; D3074 makes that harmless, as no id is used again and the others hand the step
back. *Blobs inside,* as the owner's "one file" says: a picture costs a third more in base64, and opening reads the
whole file once; moving blobs out later takes a format and a migration. *Format 2,* as format 1 named the plain-file
store's folder, which nothing has to be migrated from. *Compaction at opening only,* as nothing in the file dies while
typing, the saved session being beside it. *Removing `PlainFileStore`:* `MemoryStore` is the second store the tests
check the trait with, and a second format on disk would be a second public interface (§4). *Dependencies:* `serde`
and `serde_json`, which the workspace has; base64 and CRC-32C are written in the crate. *One store per file:*
the program keeps the canonical paths of the files its stores have open, so two spellings of one file are one, as two
stores in one program would destroy each other's lines too. A lock on the file was rejected: on Windows it keeps every
other reader out, so the file could not be copied while it is open. Second opinion (Fable), followed on every point.
Supersedes D3053 in part:
gone are the folder of files, one per step, lock entry and blob, their frame and file format 1; what stands is the
crate, its place above the kernel, and that every write is durable before the store returns. Supersedes D3067 in part:
gone is the plain-file store's `locks/`, `lock-floor` and `session`. Agreed with the owner on 2026-12-18 (Taiga #1098).
Amended 2026-12-18 with the owner's agreement (Taiga #1098).

Changed in part by D3278 (2026-12-29): the file is format 4, and its opening ids have 32 digits.

Changed in part by D3279 (2026-12-30): a file somebody changed is no longer refused. It is copied aside and read up to the change. The first line also names the document.
