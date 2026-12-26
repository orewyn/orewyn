<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# xtask

Purpose: developer tasks, run with `cargo xtask <task>`.

- `check`, `merge`, `main`, `commit-msg`, `install-hooks`: the checks and merges, shared with [orewyn/template](https://github.com/orewyn/template) ([ADR-0226](../../../../../docs/adr/ADR-0226-follow-the-orewyn-template.md)).
- `codegen [--check]`: generate `crates/orewyn/src/protocol/generated/` and `crates/orewyn/src/version.rs` from `schema/java/`.
- `extract-data`: download the vanilla server jar, run the data generator, and copy what orewyn needs into `data/vanilla/<version>/`, with a `NOTICE` in `data/vanilla/`.
- `ray-record`: ask vanilla's clip what the rays of `crates/orewyn/tests/rays` hit; it starts no server.
- `path-record --accept-eula`: ask the mobs of the vanilla server for the paths of `crates/orewyn/tests/path` ([AI design](../../../../../docs/design/ai.md#parity-with-vanilla)).
- `ai-record --accept-eula`: play the goal and brain cases of `crates/orewyn-shared/tests/ai` on vanilla's classes ([AI design](../../../../../docs/design/ai.md#parity-with-vanilla-1)).
- `anvil-record --accept-eula`: work the cases of `crates/orewyn/tests/vanilla/anvil` on a vanilla anvil and record the results and costs ([the anvil](../../../../../docs/adr/ADR-0490-the-anvil.md)).
- `food-record --accept-eula`: play the hunger, eating and healing cases of `crates/orewyn/tests/vanilla/food` on a vanilla player on each difficulty ([combat rules](../../../../../docs/adr/ADR-0166-pure-combat-rules.md)).
- `reference-upgrades --accept-eula`: record worlds of old vanilla versions and vanilla's upgrade of them ([guide](../../../../../docs/guides/reference-chunks.md#reference-upgrades)).
- `slime-tool`: fetch the library of AdvancedSlimePaper that the tests of `slime:storage` check against ([ADR-0309](../../../../../docs/adr/ADR-0309-the-slime-format-checked-against-the-tool.md)).
- `client-check --accept-eula`: drive the real Minecraft client on an instance ([guide](../../../../../docs/guides/client-check.md)).
- `screenshot --accept-eula`: join a running instance with the real client and save screenshots ([guide](../../../../../docs/guides/screenshot.md)).
- `docs [--check]`: generate `docs/reference/`.

Must not be a dependency of any other crate.
