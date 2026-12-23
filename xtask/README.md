# xtask

Purpose: developer tasks, run with `cargo xtask <task>`.

- `codegen [--check]`: generate `crates/orewyn-protocol/src/generated/` from `schema/java/`.
- `extract-data`: download the vanilla server jar, run the data generator, and copy what orewyn needs into `data/vanilla/<version>/`.
- `reference-upgrades --accept-eula`: record worlds of old vanilla versions and vanilla's upgrade of them ([guide](../docs/guides/reference-chunks.md#reference-upgrades)).
- `docs [--check]`: generate `docs/reference/`.

Must not be a dependency of any other crate.
