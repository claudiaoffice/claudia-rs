# Decision numbers: who may use which

Every branch or agent that may write decisions gets its own block of numbers **before** it starts, and records it here in the same commit as its first decision. Nobody picks "the next free number" from the folder: that is how parallel branches kept giving one number two meanings. A block is 20 numbers; ask for another when it runs out. Unused numbers in a closed block stay unused.

The Rust transition (Taiga epic E18) uses D3000–D3500, one block per milestone. Numbers below 3000 belong to the
Python predecessor and are only used by decisions imported from it (`README.md`).

## Handed out

| Range | Given to | Date | State |
| ----- | -------- | ---- | ----- |
| D3000–D3019 | E18.0 M0 Groundwork | 2026-12-15 | open |
| D3020–D3039 | E18.1 M1 Kernel | 2026-12-15 | open |

| D3040–D3059 | E18.1 M1 Kernel | 2026-12-15 | open |
