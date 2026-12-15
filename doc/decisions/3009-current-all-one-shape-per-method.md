---
id: D3009
title: "One shape per method"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Protocol 4, part 1: the rules"
supersedes: []
superseded-by: []
---

# D3009 · One shape per method

The 15 methods whose parameters differ per app (`add_object`, `add_image`, `add_container`, `move_object`,
`resize_object`, `rotate_object`, `remove_object`, `objects`, `slide`, `print_setup`, `export_office`, `search_find`,
`search_preview`, `search_replace`, `write_words`) get one set of parameters, with an `Anchor` where the apps differed in
where. A parameter an app has no use for is refused there with `bad_request`, not given a meaning of its own.

**Notes.** The web and the AI tools no longer need to know which app they talk to before they can call a method
(transition plan, "One name, several shapes"). Rule R5 of `doc/protocol/protocol-4.md`; agreed with the owner, 2026-12-15.
