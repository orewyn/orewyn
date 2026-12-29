<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-contracts

Purpose: everything about a plugin that is not running code, so that the kernel can name contracts without Wasmtime. Plugin IDs, the manifest and the `orewyn:manifest` custom section, toggles from the config, permission approval, the dependency graph and the field conflict check.

Public API: `PluginId`, `Manifest`, `manifests_from_wasm`, `manifests_from_section`, `wasm_with_manifests`, `import_problems` (what the manifests of a package do not ask for of its component), `Toggles` (with `enabled_in` for a group that is not an ID prefix), `Approvals`, `missing_approvals`, `resolve`, `Resolved`, `field_conflicts`.

Notes: fuzz targets for the manifest and the section are in `fuzz/` (`cargo +nightly fuzz run manifest`, `manifest_section`, `manifest_package`).

The generated contracts are in [`contracts`](src/contracts/README.md) (feature `instance`).

`orewyn` re-exports the modules as `orewyn::plugin`, next to the host.

Must not depend on: `orewyn`, Wasmtime, or any crate of the workspace but `orewyn-model` and `orewyn-shared`.

`WorldSelect` and the world pattern rules, and the events `orewyn:world/player-entered` and `orewyn:world/player-left`.

`Band`, the sidecar event definitions (`EventDef`, `parse_sidecar`, `host_events`), `EventSub` with decision kinds, `[events.defines]` for plugin-defined events, and `conflict_report` (`Report`, `Problem`). `field_conflicts` no longer checks events; the report does.

The host component `host:player/position`.

Component schema versions in the manifest (`components.<id>.version`, `migrates-from`), `read-versions` on a query and `dropped-components` ([ADR-0063](../../docs/adr/ADR-0063-component-versions-and-the-reader-rule.md)).
