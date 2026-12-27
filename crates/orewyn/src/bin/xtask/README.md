<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# xtask

Purpose: developer tasks, run with `cargo xtask <task>`.

- `check`, `merge`, `main`, `commit-msg`, `install-hooks`: the checks and merges, shared with [orewyn/template](https://github.com/orewyn/template) ([ADR-0226](../../../../../docs/adr/ADR-0226-follow-the-orewyn-template.md)).
- `codegen [--check]`: generate `crates/orewyn/src/protocol/generated/` and `crates/orewyn-model/src/version.rs` from `schema/java/`.
- `extract-data`: download the vanilla server jar, run the data generator, and copy what orewyn needs into `data/vanilla/<version>/`, with a `NOTICE` in `data/vanilla/`.
- `reference-upgrades --accept-eula`: record worlds of old vanilla versions and vanilla's upgrade of them ([guide](../../../../../docs/guides/reference-chunks.md#reference-upgrades)).
- `docs [--check]`: generate `docs/reference/`.

Must not be a dependency of any other crate.
