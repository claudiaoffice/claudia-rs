---
id: D3006
title: "The protocol is version 4; minor versions for additions"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 Protocol 4, part 1: the rules"
supersedes: []
superseded-by: []
---

# D3006 · The protocol is version 4; minor versions for additions

`hello` carries `"protocol": 4`; the welcome answers with the version it chose and `supported`, the versions the core
speaks. A core that does not speak the client's version closes with 4426 before it looks at credentials (as D2162,
D2163). Within protocol 4, additions that an older client may ignore (a new method, a new optional field, a new event)
raise the minor version (4.1, 4.2); anything else is a new major version, with a changelog entry and a decision
(CONTRIBUTING, rule 5).

**Notes.** The web and the core are released together for now, but the desktop shells and later third-party clients are
not; the minor version lets them say what they can use without a new major version for every addition. The owner agreed to minor versions from the start (2026-12-15), rather than once a client is released apart from the core. Rule R2 of `doc/protocol/protocol-4.md`; agreed with the owner, 2026-12-15.

Amended 2026-12-19 with the owner's agreement (Taiga #1113), wording only: the rule applies from protocol 4's first
release. Before it, the coding standards' §4 applies: a breaking change keeps the version, and is recorded in the
decision log and the changelog (as D3135 is).
