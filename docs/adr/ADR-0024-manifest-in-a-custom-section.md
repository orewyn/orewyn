# ADR-0024. Put the manifest in a custom section of the package

## Context

The host must know a plugin's dependencies, permissions, queries and events before it runs any of its code, and a side file would drift from the code.

## Decision

- A package is one WebAssembly component. Its custom section `orewyn:manifest` holds one or more manifests as TOML documents, separated by a line that holds only `---`.
- A native plugin passes the same TOML text to `Manifest::parse`.
- The host reads top-level sections only, and refuses a package with the same plugin ID twice, a section over 256 KiB or more than 64 manifests.
- Each plugin ID in a package gets its own copy of the component, and the host passes the ID to the guest's `init`, so one component can supply a parent and its children.
- In `init` the guest reports the components it reads and the contracts it calls. The host refuses to load a plugin whose code uses more than its manifest declares.

## Consequences

A package cannot lie about its needs without the host noticing at load. Tests attach a manifest to a built component by appending one custom section.
