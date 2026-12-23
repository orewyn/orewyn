# 0026. The manifest lives in a custom section of the package

Status: accepted

## Context

An admin sees plugin IDs, not files, and one WebAssembly file can supply many plugins ([plugins](../design/plugins.md)). The host must know a plugin's dependencies, permissions, queries and events before it runs any plugin code. A side file would drift from the code. Native foundations have no WebAssembly file but need the same manifest.

## Decision

- A package is one WebAssembly component. Its custom section `orewyn:manifest` holds one or more manifests. Each is a TOML document; a line that holds only `---` separates two documents.
- A native foundation passes the same TOML text to `Manifest::parse` at compile time.
- `orewyn-plugin` reads the section with `wasmparser`, looks at the top-level sections only, and refuses a package with the same plugin ID twice, a section over 256 KiB, or more than 64 manifests.
- Each plugin ID in a package gets its own copy of the component. The host passes the ID to the guest's `init` function, so one component can supply a parent and its children.
- The guest also reports, in `init`, which components it reads and which contracts it calls. The host compares both lists with the manifest and refuses to load a plugin whose code uses more than its manifest declares.

## Consequences

Tests can attach a manifest to a built component by appending one custom section. A package cannot lie about its needs without the host noticing at load. Scaling scopes other than `instance` are refused with the milestone that adds them.
