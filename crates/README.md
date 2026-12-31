# crates

The Rust crates of the Cargo workspace, one folder per crate, named as in the transition plan's crate layout
(`claudia-core`, `claudia-composes`, …). The workspace's `Cargo.toml` and the toolchain and lint settings are at the top
of the repo. Arrives with E18.0 (M0).

| Crate                   | What                                                                               |
| ----------------------- | ---------------------------------------------------------------------------------- |
| `claudia-core`          | The kernel: ids, steps, the history, sequences, registers, locks; no I/O           |
| `claudia-composes`      | The engine of composes: the text model, read from the kernel's content (D3124)     |
| `claudia-composes-office` | Word files and OpenDocument texts to and from the text of a compose, with what is lost (D3241, D3252, D3283) |
| `claudia-encrypt`       | The only crate that depends on cryptography: key slots, epochs, signatures, TLS (D3192) |
| `claudia-document-file` | Where a document is kept on disk: one file of JSON Lines (D3087, D3203)      |
| `claudia-docx`          | Word files as typed values, read and written; "MIT OR Apache-2.0" (D3243)          |
| `claudia-exchange`      | What two apps share of a document as plain values, for import and export (D3241)   |
| `claudia-golden`        | The golden files of import and export: the corpus and its comparison (D3018)       |
| `claudia-linux`         | The Linux desktop client: GNOME windows around the web UI, the core in the same program (D3321) |
| `claudia-odf`           | OpenDocument files (odt; what ods and odp share with it); "MIT OR Apache-2.0" (D3243) |
| `claudia-office`        | The loss report, and what an import leaves in its document (D3242, D3247)          |
| `claudia-office-package` | Office files as packages: safe zip, XML, `Unread`; "MIT OR Apache-2.0" (D3243) |
| `claudia-ooxml`         | What docx, xlsx and pptx files share; "MIT OR Apache-2.0" (D3243)                  |
| `claudia-protocol`      | Protocol 4's types, with their JSON Schema (D3014)                                 |
| `claudia-py`            | The PyO3 shims of the transition (D3016)                                           |
| `xtask`                 | The gate and the project's other tasks                                             |
