<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::plugin

Purpose: everything about a plugin that is not running code. Plugin IDs, the manifest and the `orewyn:manifest` custom section, toggles from the config, permission approval, the dependency graph and the field conflict check.

Public API: `PluginId`, `Manifest`, `manifests_from_wasm`, `manifests_from_section`, `wasm_with_manifests`, `Toggles` (with `enabled_in` for a group that is not an ID prefix), `Approvals`, `missing_approvals`, `resolve`, `Resolved`, `field_conflicts`.

Notes: fuzz targets for the manifest and the section are in `fuzz/` (`cargo +nightly fuzz run manifest`, `manifest_section`, `manifest_package`).

Must not depend on: `orewyn::protocol`, Wasmtime.

Since 0.0.3: `Scope`, `ScopeSettings`, `WorldSelect`, `check_scope` and the world pattern rules, and the events `orewyn:world/player-entered` and `orewyn:world/player-left`.

Since 0.0.4: `Band`, the sidecar event definitions (`EventDef`, `parse_sidecar`, `host_events`), `EventSub` with decision kinds, `[events.defines]` for plugin-defined events, and `conflict_report` (`Report`, `Problem`). `field_conflicts` no longer checks events; the report does.

Since 0.0.6: region scope is allowed when the manifest declares `region`; a plugin at a scope below instance may not subscribe to an event without a world; the host component `host:player/position`.

Since 0.0.7: component schema versions in the manifest (`components.<id>.version`, `migrates-from`), `read-versions` on a query and `dropped-components` ([ADR 0080](../../../../docs/adr/0080-component-versions-and-the-reader-rule.md)).
