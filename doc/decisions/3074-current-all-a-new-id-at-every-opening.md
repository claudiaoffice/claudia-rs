---
id: D3074
title: "The id in a dot is drawn anew at every opening of a replica and never used again"
status: current
applies-to: all
date: 2026-12-17
round: "E18.1 Kernel: opening ids (#1087), from the talk on the first P2P cut's architecture (#1078)"
supersedes: []
superseded-by: []
---

# D3074 · The id in a dot is drawn anew at every opening of a replica and never used again

The id in every dot (D3024) names one **opening** of a replica, not a device: the host draws 64 random bits every
time it opens a replica, after a panic or a crash too, and never uses them again. The kernel calls it `OpeningId`
(`DeviceId` before); it still draws no randomness, and the step format encodes it as before. A replica is opened
with its opening id (`Replica::open`, `Replica::new`), and the counters of a new opening start at 1. Undo is per
author and opening: an author undoes what they did in this opening, so undo reaches back only to its start.

After a crash, `Replica::recover` ends the saved session, if any, as a step of the current opening, and releases every
claim not released of the openings the caller names: those not closed cleanly, which the program keeps beside the
store, an opening added before its first claim and removed once its claims are released (Taiga #1041, #1045). It
releases exactly the openings named, the current one only if named, and returns the step and the releases it made, to
be sent. The recovered result is another opening's step behind its author's old claim: hidden until the release, which
follows at once, and the claim is kept for good (D3032). A release may be made in one opening for a claim of another;
the kernel does not check who releases, as before. Where other decisions say "device id" or "device" for the id in a
dot (D3033, D3037, D3043, D3047), read "opening id".

**Notes.** *Why:* with one id per device and document kept in the store, a replica's file copied or mailed to someone
else goes on counting under the same id, and its next step gets the same id as the original's next step, though they
are different steps; when the copies meet, each takes the other's step for one it has, and they never agree again,
without an error. A store restored from a backup counts on from yesterday and gives out ids sent today. No check for
copies catches every case; a new id per opening rules them out. Second opinion (Fable), which found the backup case.
Rejected: ids derived from the hardware (copies on one machine collide, cloned virtual machines, privacy).

*Costs, accepted by the owner:* undo reaches back only to the start of the opening, as office programs lose undo on
closing; a person can still start a branch from an earlier state. Each opening that makes a change adds 16 bytes to
every version vector, about 160 KB after 10,000 editing openings (compacting them: Taiga #1086). An opening that only
reads makes no dot and appears nowhere; one that recovers makes releases, so it enters the lock stream's version
vector. Each crash leaves one claim kept for good (D3032), as the recovered result was pending behind it; making the
result under the crashed opening's id instead was rejected, since that uses an id again. A lock session's result is
text, which merges by ids, so being counted after the release changes nothing that shows.

*Recovery's shape* (second opinion, Fable): one call, so that nothing is edited between the result and the releases;
not at opening, which would then make steps; the openings named exactly, so the kernel need not know what the list
means. Recovering again after a failure goes on from there: a result made before, by any opening, is found by the id
the saved session names, and a released claim is not released again. A list restored from a backup releases nothing
twice here; two releases of one claim made elsewhere agree on the first (`release_of`). The program must never take the
list from a copied file (the recovery token the architecture note names, before files travel in M9).

*Who releases:* `Replica::release` and the lock stream take a release of any claim from anyone, so `MakeError::NotHeld`
(D3065) still means only a claim not here or released already. A check where the release is made would protect
nothing, as a received release is not checked either; who may release belongs to signing (M9). When it comes, a
release must count when made by the claim's author in any opening, not only by its claimant, or recovery breaks.

The author id is per author and document, kept beside the store by the program; the kernel takes it in. Supersedes
D3024 in part: the id is per opening of a replica, not per device and document. Supersedes D3031 in part: undo is per
author and opening. Supersedes D3068 in part: recovery releases the claims of the openings named, not those of its
device. Agreed with the owner on 2026-12-17 (Taiga #1078, #1087).

Superseded in part, 2026-12-26, by D3196: the opening id is no longer drawn but taken from the opening's public key, and
has 128 bits; a release counts only if the user of its opening is the claim's user or an owner. That each opening has an
id of its own, never used again, stands.

Changed in part by D3267 (2026-12-29): an opening begins as somebody signs in, not as the document opens.

Changed in part by D3278 (2026-12-29): an opening id has 128 bits.
