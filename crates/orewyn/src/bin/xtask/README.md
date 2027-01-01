<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# xtask

Purpose: developer tasks, run with `cargo xtask <task>`.

- `check`, `merge`, `main`, `commit-msg`: the checks and merges, shared through the copier template ([ADR-0226](../../../../../docs/adr/ADR-0226-follow-the-orewyn-template.md)).
- `check` also fails a change that raises the total of a ratchet above that of main ([ratchets](../../../../../docs/design/coding-standards.md#ratchets)).
- `codegen`: check `schema/java/` against the vanilla packets report. The build generates the codecs.
- `extract-data`: download the vanilla server jar, run the data generator, and copy what Orewyn needs into `data/vanilla/<version>/`, with a `NOTICE` in `data/vanilla/`.
- `reference-upgrades --accept-eula`: record worlds of old vanilla versions and vanilla's upgrade of them ([guide](../../../../../docs/guides/reference-chunks.md#reference-upgrades)).
- `docs [--check]`: generate `docs/reference/`.
- `audit-issues`: fail when a row of the vanilla audit names a closed issue. A scheduled workflow runs it.
- A task that takes `--accept-eula` also takes `eula=true` in the `eula.txt` of the folder you run it from as the answer.

Must not be a dependency of any other crate.
