---
id: D3218
title: "Once the last place that has a document is removed, its author goes on on main and the device waits for nobody"
status: undecided
applies-to: all
date: 2026-12-28
round: "E18.14 Devices find each other, documents can be shared: removing the last place (Taiga #1246)"
supersedes: []
superseded-by: []
---

# D3218 · Once the last place that has a document is removed, its author goes on on main and the device waits for nobody

Ana removes the last place that has "Thesis". From then on the document is as one that was never on another device (D3181):

- what she wrote apart is merged into main, without a question, and she writes on on main;
- the bar "Not connected to other devices" goes and does not come back;
- claims of others that nobody released are let go, as at the first meeting of a copied file (D3228).

As long as another place has the document, connected or not, nothing changes. Ben's device is told nothing (D3215).

**If the document meets another device again**, whoever sends it, whether both wrote is judged as at the first meeting of a copied file
(D3228 as amended): the other wrote too if who made their step had not seen the last step made on her device. That she is alone is
`alone` in the document's `met.toml`, which goes at that meeting.

| Since then | What happens |
| --- | --- |
| Only one of the two wrote | Both have it in the document; nobody is told |
| Both wrote; Ben was apart, as his device still waits for hers | Main is Ana's text. Ben stays on his branch. Both are told |
| Both wrote, and the other side was not apart either: Ben had removed Ana too, or went on with Cleo | Both wrote on main, so both texts come together there. No typed word is lost, but where Ana deleted a sentence that Ben changed, only what he typed in it is left. Whoever removed the last place is told; the others are not, as their devices can't know |

The owner chose the last row on 2026-12-28: "Merge, with a note. Both texts come together, and whoever removed the last place is told." The
note reads

- "{name} also wrote in this document while you didn't share it. Both texts are together in it now."
- to oneself: "You also wrote in this document on another device while you didn't share it. Both texts are together in it now."

It names the first who wrote, as D3207's does, and stays after a reload and a restart. In protocol 4, `Branch` has `together` for it:
main as somebody else wrote on it, both texts being in it.

What is being typed as they meet counts as written: the lock session ends first, as for a device apart. Only what a crash left unfinished
can't be known before somebody signs in. If the devices meet in that moment, both texts come together, and the note says so.

**Special cases**

- *Nobody is signed in:* each user goes back to main as they sign in.
- *On a branch kept since both wrote* (D3180): she stays on it, without the bar. Nobody offered to merge it.
- *Who came in and is not confirmed yet* (D3209) stays on their branch, without the bar, while a claim of somebody else is still to be let
  go: on main, what they wrote would be hidden behind it. They go to main once they are confirmed.
- *The note names main* when what the other wrote apart has been merged into main meanwhile, as here: the branch would lack what came
  after.
- *What Ben wrote apart had come before she removed him*, over a connection that broke: she is told as she goes back to main, as no
  meeting may ever do it.

**How the device knows.** Removing a place writes, in the same file and at once, which documents have no place left (`without_place` in
`places.toml`). Each document host is then told, again after a restart if need be, and the entry goes once it has kept it. A place that
has the document again meanwhile takes the entry back. A document the place had once and then deleted counts too: `had` in its entry of
`places.toml` keeps it.

**Notes.** *Example.* Ben's laptop is gone for good. Ana removes it, and could otherwise do nothing against the bar, while all she wrote
stayed on a branch.
*Rejected:* only hiding the bar and writing on on the branch. Nothing would ever mix, but main would stay old: a copy or a backup of the
file, opened elsewhere, would show the text without anything written since, as the branch she is on is kept beside the file, not in it.
*Limits:* a document whose other place deleted its copy, but was not removed, goes on waiting. So does one whose file somebody puts back
from a backup (D3226, D3227). Amends D3180 (texts may come together without being asked), D3181 (when a device waits) and D3226 (a document
that was shared then counts as one that was not). Second opinion: Fable, for main, who asked for the state on the disk instead of a step
done once, for letting go of the claims, and for the note to name main.
