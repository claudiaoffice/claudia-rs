---
id: D3210
title: "Inviting and coming in over protocol 4"
status: current
applies-to: all
date: 2026-12-27
round: "E18.14 Devices find each other, documents can be shared: inviting (Taiga #1214)"
supersedes: []
superseded-by: []
---

# D3210 · Inviting and coming in over protocol 4

- `add_user {user, role}` and `new_code {user}` answer `{code}`; only an owner may ask. The device keeps the code nowhere.
- The hello of somebody invited has `one_time_code` beside the password they choose. A code that lets nobody in is `code_wrong`,
  `code_used` or `code_replaced`. A password that is too easy, or somebody else signed in, is said before the code is used up.
- `roster` says of each person how they stand: a user, a user whose code somebody tried again, invited, not confirmed yet, or a code
  used twice. The event `roster_changed` asks the window to read it anew.
- The event `out`, and the same field of the welcome, say why somebody is out.

On Ben's device his slot is stored first, then his record: after a crash between the two, the code still works.

**Notes.** A wrong password never says more (D3194). A code may, because only who knows both the name and the code can find the invitation.
Agreed with the owner on 2026-12-27.
