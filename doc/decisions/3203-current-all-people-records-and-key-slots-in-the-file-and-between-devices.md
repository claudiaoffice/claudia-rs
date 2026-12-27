---
id: D3203
title: "People records and key slots are lines of the document file, format 3, and reach every device before the steps"
status: current
applies-to: all
date: 2026-12-26
round: "E18.14 Devices find each other, documents can be shared: the base for both tracks (Taiga #1204)"
supersedes: []
superseded-by: []
---

# D3203 · People records and key slots are lines of the document file, format 3, and reach every device before the steps

**In the file.** Format 3 adds three kinds of line to D3087's:

```text
{"t":"people","id":"<64 hex>","b":"<base64>","crc":"…"}
{"t":"key-slot","hash":"<64 hex>","b":"<base64>","crc":"…"}
{"t":"drop-key-slots","hashes":["<64 hex>",…],"crc":"…"}
```

The id of a people record and the hash of a key slot are the SHA-256 of their bytes, which the caller gives, as for a blob
(D3054). The store judges nothing. A record or slot that is here already is passed over. A file of an older format is refused,
and the error says that an older version of claudia made it.

**A dropped key slot never comes back.** The file keeps its hash and refuses the slot from then on. Its line is gone from the file at
the next opening, whatever the file's size, so that an old password or a used code no longer opens this copy.

**Between devices.** After the hellos, before its have (D3162), each end sends *people have*: the ids of its people records and the
hashes of its key slots, the dropped ones too. The other answers with *people*: what is lacking, in parts of 64 KiB, or one
larger record alone. As the have comes later, all of it arrives before any step. In the same request the connection is
subscribed to people records and key slots that come later. Each device passes on what is new to it, once, to every
connection but the one that brought it. *People have* may be sent again at any time, to ask anew.

**A first replica** keeps what comes before the document's creating step in memory, 16 MiB at most, and writes it to the file before
that step.

**Limits.** A people record has 4 MiB at most, a key slot 4 KiB; a larger one closes with "limit". Of more than 1,024 key slots of
one document, those that come later from another device are passed over, and the connection stays; one made here is always kept.

**Notes.** Changes D3087's format and D3162's order. *Dropped for good:* a device that has not unlocked the document can't know that a
slot was deleted. It would bring it back at every connection, and the file would be compacted at every opening (Fable). A slot has
a random nonce, so an honest one never comes twice. So only a slot that a people record deletes may be dropped, never one that no
record names yet, since its record may still be on its way over another connection. *The order:* D3194 wants slots in the
order of their hashes. They are read so, but stand in the file as they came. *Unused slots* (D3194) are sent like any other, as a
locked device can't tell them apart. The last two wait for E18.9's file. Second opinion: Fable. Agreed with the owner on 2026-12-27.
