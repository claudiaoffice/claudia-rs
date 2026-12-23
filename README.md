# claudia

An open-source, local-first office suite (composes, computes, creates), peer-to-peer application with a Rust core. Every participant keeps a full replica of a document; replicas converge without a central server.

To try it, build the web UI once, then start claudia and open <http://127.0.0.1:8765>:

```bash
(cd web && npm ci && npm run build)
```

```bash
cargo run
```

Your documents are kept in the system's folder for programs' data, on Linux `~/.local/share/claudia`.

- What claudia is for: [doc/product-vision.md](doc/product-vision.md)
- How we work: [CONTRIBUTING.md](CONTRIBUTING.md)
- How code is written: [doc/coding-standards.md](doc/coding-standards.md)

Licence: GNU GPL version 3 or (at your option) any later version ([LICENSE](LICENSE)).
