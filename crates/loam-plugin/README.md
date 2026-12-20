# loam-plugin

Purpose: everything about a plugin that is not running code. Plugin IDs, the manifest and the `loam:manifest` custom section, toggles from the config, permission approval, the dependency graph and the field conflict check.

Public API: `PluginId`, `Manifest`, `manifests_from_wasm`, `manifests_from_section`, `wasm_with_manifests`, `Toggles`, `Approvals`, `missing_approvals`, `resolve`, `Resolved`, `field_conflicts`.

Notes: fuzz targets for the manifest and the section are in `fuzz/` (`cargo +nightly fuzz run manifest`, `manifest_section`, `manifest_package`).

Must not depend on: `loam-protocol`, Wasmtime.
