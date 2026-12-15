# E18.0 · One source for the protocol's types

The types of protocol 4 are Rust types in `crates/claudia-protocol` (D3014). They implement part 3 of
`doc/protocol/protocol-4.md`: the shared types, the handshake, the 19 methods and 12 events of M2, and the 21 methods
and 4 events of M3.

```
Rust types ──schemars──▶ doc/protocol/protocol-4.schema.json ──json-schema-to-typescript──▶ web/app/lib/protocol-4.generated.ts
           cargo xtask protocol                                 npm run protocol (in web/)
```

| Check                                       | Where                 | Fails when                                   |
| ------------------------------------------- | --------------------- | -------------------------------------------- |
| `must_not_break_the_kept_schema_is_what_…`  | the gate's tests      | the kept schema is not what the types say    |
| `npm run protocol:check`                    | the web job in CI     | the kept TypeScript is not what the schema says |

## How it is built

- **One table** (`table.rs`): a macro lists every method with its parameters, answer and effect, and every event with
  its data. Both `METHODS` and `EVENTS` for the Rust side and the schema's `Methods` and `Events` are made from it.
  In TypeScript a method is `Methods['replace_text']['params']`, `['result']` and `['effect']`, the effect as a literal.
- **Draft-07** (D3015), so that tuples such as `CharId` become `[string, number]`.
- **Four hand-written schemas**, each for a reason the derive cannot express:
  - `Nullable<T>`, a marker named in `#[schemars(with = …)]`: a field that is always sent but may be `null` is
    required and `T | null`. Derived, schemars makes every `Option` field one that may be left out, and its
    `required` attribute drops the `null`.
  - `ProtocolVersion`: the constant 4 in `hello` and `welcome`; any other version is refused with a reason.
  - `EphemeralEvent`: `{ sender } & Ephemeral`. Derived, the flattened enum is inlined and its TypeScript is called
    `EphemeralEvent1`.
  - `CommandEvent`: a viewer's event (step and version) or the whole detail, all five fields of it. Partial details
    are refused when read; derived, they were dropped without a word.
- `Empty` (`{}`) is `Record<string, never>` in TypeScript (`tsType` in its schema): an empty interface accepts any
  value and fails the web's lint.
- `TypedLater` stands for what part 3 leaves "as in protocol 3, typed with M4" and later (styles, lists, labels,
  fields, page numbers, the states of computes and creates); it is `unknown` in TypeScript.
- **`deny_unknown_fields` everywhere but three types**, which cannot have it because they need `flatten`:
  `EphemeralEvent` (its kind beside its sender), and `ComposesState` and `UntypedState`, which hold the rest of a
  state as in protocol 3 on purpose. Answers that add to `Done` repeat its two fields rather than flatten it.
- Fields keep their order in the schema (`preserve_order`), so `op` and `kind` come first in a union.
- `claudia-protocol` is declared in `[workspace.dependencies]` with a version, so cargo-deny does not count it as a
  wildcard.

## Assumptions

- The `typing` ephemeral carries `{ on: boolean }`, as the web reads it today; part 3 types only `preview`.
- Lengths in `PageSetup`, counters in `CharId` and `ConnectionId` are unsigned 32-bit numbers; a request id (`cause`)
  is an integer or a string.
- Bounds the design states (`log`'s limit 1–5000) are in the schema as `minimum` and `maximum`; checking them is the
  server's job (M2, "parameter checks generated from the protocol 4 schema").

## Not done

- The request, answer and error frames (D3005) and the error codes (D3012) are not typed yet: the web's link layer
  handles framing, and M2 builds the server that answers. Likewise the role a method needs.
- The web does not use the new file yet; M2 moves it over and deletes `protocol.generated.ts` (protocol 3). Unlike
  that file, the new one has no runtime `EFFECTS` map or `PROTOCOL` constant: json-schema-to-typescript writes types
  only. M2 decides whether the web derives them or `xtask` writes them.

- A `hello` in another protocol fails to read with an English sentence. Reading frames is M2's; it turns this into an
  error code with the version as a parameter, as coding standards §6 asks, rather than passing the sentence on.

## What could not be run

- `npm run build` in `web/` was not run; the new file is imported nowhere yet.
- CI has not run the new web step yet; it ran locally.
