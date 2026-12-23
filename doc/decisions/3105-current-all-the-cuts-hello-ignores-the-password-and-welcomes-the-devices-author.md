---
id: D3105
title: "The cut's hello ignores the password and welcomes the device's author; a hello that creates ignores the URL's id"
status: current
applies-to: all
date: 2026-12-19
round: "E18.2 Server shell: the window's WebSocket (#1042)"
supersedes: []
superseded-by: []
---

# D3105 · The cut's hello ignores the password and welcomes the device's author; a hello that creates ignores the URL's id

In the first P2P cut every window of a device is its author's (D3086): the hello's `password`, `recovery_key` and
`access` are not read, and the welcome's `user` is the device's author's name (the settings', or `--author-name`'s),
not the hello's `user`. `hello { create: true }` makes a new document whatever id the URL names, and the welcome's `doc`
names it; the window connects to that id from then on. The rest of protocol 4's welcome, for the cut:

- `id`: the window's number in its document host, counted from 0; `role`: owner; `app`: composes; `branch`: `main`.
- `color`: one of protocol 3's three colours, picked by the author's id; every window of the author has it.
- `people`: the author's other windows on the document, each with the author's name and colour.
- `version`: opaque to the client (D3010): each opening of the version vector as 16 lowercase hexadecimal digits
  (D3110), `:`, its last counter in decimal, in the openings' order, joined by `,`; empty before any step.
- `presence` and `checkpoints` empty; `limits.max_text` 32 767, as protocol 3; `locale` the hello's, else `en`;
  `connected` and `apart` the document host's (D3129).

**Notes.** Credentials come with the cryptography (M9); until then a password checked against nothing would only
refuse the device's own person. Taking the name from the device keeps one name per author on the document, which
presence shows to peers (#1061). Creating by the URL's id would let a window name a folder the device draws (D3110).
Second opinion (Fable): agreed; the web must reconnect to the welcome's `doc`, which it does. Agreed with #1048 in the
shared `intercom` file. Taiga #1042.

Agreed by the owner on 2026-12-19, as written (decisions review).

Superseded in part, 2026-12-23, by D3098: gone is that the welcome's `user` is always the settings' or `--author-name`'s;
it is the name typed as the document was created here, if there is one. The hello's `name` and `user` are read when it creates
(D3097). What stands: everything else.
