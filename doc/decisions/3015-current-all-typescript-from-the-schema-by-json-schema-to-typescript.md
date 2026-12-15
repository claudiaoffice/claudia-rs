---
id: D3015
title: "The web's protocol types are generated from a draft-07 schema by json-schema-to-typescript"
status: current
applies-to: all
date: 2026-12-15
round: "E18.0 One source for the protocol's types"
supersedes: []
superseded-by: []
---

# D3015 · The web's protocol types are generated from a draft-07 schema by `json-schema-to-typescript`

The Rust types of `claudia-protocol` (D3014) derive a JSON Schema with `schemars`, written as draft-07.
`cargo xtask protocol` writes it to `doc/protocol/protocol-4.schema.json`, which is kept in the repository so that a
review shows every change of the protocol. In `web/`, `npm run protocol` turns that file into
`web/app/lib/protocol-4.generated.ts` with `json-schema-to-typescript`, a development dependency. Neither file is
edited by hand.

Two checks keep the three in step: a Rust test fails when the kept schema is not what the types say, and the web's CI
job fails when the TypeScript is not what the schema says.

**Notes.** Draft-07, not schemars' default 2020-12: `json-schema-to-typescript` understands tuples (`CharId`) only in
the form of draft-07. A generator of our own in `xtask` was the alternative: no npm dependency and full control of
the output, but a few hundred lines to keep. Until M2 moves the web to protocol 4, the generated file of protocol 3,
`protocol.generated.ts`, stays beside it, unchanged. Agreed with the owner, 2026-12-15.
