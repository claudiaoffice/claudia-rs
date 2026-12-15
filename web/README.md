# web

The Nuxt web UI, imported with its history from `claudiaoffice/claudia` at commit 52af93e. It speaks protocol 3 to the
Python server until the Rust core serves it (E18.2 on).

From this folder: `npm ci`, then `npm run lint`, `npm run coverage` (the unit tests with their coverage thresholds),
`npm run typecheck` and `npm run build`. It depends on `../layout` (`@claudia/layout`). Some tests read shared cases from
`../tests/fixtures`.
