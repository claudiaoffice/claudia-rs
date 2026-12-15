# Changelog

Changes to claudia's public interfaces: the protocol between the core and its clients, the protocol between peers and
the document file (CONTRIBUTING rule 5). Newest first.

## Unreleased

### Protocol 4

- The types of protocol 4 are Rust types in `claudia-protocol` (D3014): the handshake, the 19 methods and 12 events of
  M2 and the 21 methods and 4 events of M3, as `doc/protocol/protocol-4.md` part 3 designs them. They derive the
  schema `doc/protocol/protocol-4.schema.json`, from which the web's `protocol-4.generated.ts` is generated (D3015).
  No core speaks it yet; the Python server speaks protocol 3.
