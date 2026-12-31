---
id: D3272
title: "The protocol between devices, 1.0: inside TLS, for the same version only, and an older claudia is told so in the clear"
status: current
applies-to: all
date: 2026-12-29
round: "E18.9 Only the people I choose can read my document: step 2, track B (Taiga #1229)"
supersedes: []
superseded-by: []
---

# D3272 · The protocol between devices, 1.0: inside TLS, for the same version only, and an older claudia is told so in the clear

**What changes from 0.2** (D3160, D3202), besides TLS around everything (D3187):

- The preamble is `claudia`, a zero byte and the version, 12 bytes. The 32 random bytes are gone: a tag is made with TLS's exported secret.
- The hello has no `device` any more, and neither has the device hello. Each end knows the other's id from the key it proved.
- The 5 seconds of D3163 are for TLS, the preamble and the hello together. Silence during TLS is quiet as at any time (D3164).
  A connection counts as in its hello from its first moment
  (D3186, D3213). One that has to make room before TLS is done is closed without a reason, as there is nothing to say it on.
- Whether a connection is quiet (D3164) is judged by the bytes on the network, under TLS.

Version 0.3 (D3265) came into `main` first; 1.0 has what it changed: catch-up doesn't promise that a step comes after what it follows, and
*have* counts what is kept.

**The same version only.** Until the first stable release, two ends talk only if both the major and the minor version are the same, as D3202 had
it for 0.x. The next steps of E18.9 change the messages again.

**An older claudia** begins with its preamble in the clear. Whoever is dialled by one answers with the preamble of 1.0, also in the clear, says
nothing else and closes. The older one then ends with its own reason "version" and waits 30 seconds. Whoever dials one ends with "version" too.
The log says, once a minute at most, that a device with an older claudia was refused. Neither ever goes on in the clear.

**Notes.** D3160 kept the major version at 0 until the first stable release; the architecture note, agreed on 2026-12-27, makes it 1.0. *Rejected:*
a new major version for each later break, as 1.0 promises nobody anything yet; and to let TLS refuse an older claudia, which would take TLS's
answer for something that is no claudia. Somebody in between can still pretend that the other end is older, and so keep two devices apart, which
they could do anyway. *What a person sees* is not settled: a place with an older claudia shows "not online" (`doc/open-points.md`). Second
opinion: Fable. Supersedes in part: D3160, D3163, D3202. Agreed with the owner on
2026-12-29.

Changed in part by D3278 (2026-12-29): the protocol is 1.1, with opening ids of 16 bytes.
