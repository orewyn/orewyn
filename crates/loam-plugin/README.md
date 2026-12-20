# loam-plugin

Purpose: everything about a plugin that is not running code. Plugin IDs, the manifest and the `loam:manifest` custom section, toggles from the config, permission approval, the dependency graph and the field conflict check.

Public API: `PluginId`, `Manifest`, `Package`, `Toggles`, `resolve`.

Must not depend on: `loam-protocol`, Wasmtime.
