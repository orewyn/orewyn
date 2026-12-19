# xtask

Purpose: developer tasks, run with `cargo xtask <task>`.

- `codegen [--check]`: generate `crates/loam-protocol/src/generated/` from `schema/java/`.
- `extract-data`: download the vanilla server jar, run the data generator, and copy what Loam needs into `data/vanilla/<version>/`.
- `docs [--check]`: generate `docs/reference/`.

Must not be a dependency of any other crate.
