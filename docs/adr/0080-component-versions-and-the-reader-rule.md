# 0080. Component schema versions, layout hashes and the reader rule

Status: accepted

## Context

A plugin that defines a component can change its layout. Other plugins read that component by position and size; a silent change corrupts them. The design says a schema change needs a migration.

## Decision

- A component definition in a manifest has `version`, a positive integer (default 1), and the existing `size`. Host components have fixed versions in the binary.
- A reader declares the version it reads (`read-versions` in the query table, per component, default 1). A manifest lists components it no longer defines under `dropped-components`.
- A component's layout is its row size (`size`; rows are fixed plain data). `ponytail:` the host compares the sizes of the live and the new manifest and keeps no separate hash; it hashes if layouts get fields. At a reload:
  - a changed layout with the same version is refused;
  - a lower version is refused (no down-migrations);
  - a higher version needs a migration from the live version ([ADR 0081](0081-migrations-on-column-copies.md));
  - a version change is refused while another enabled plugin reads the component at the old version, unless the reader is in the same set and declares the new version;
  - a component that disappears is refused unless the new manifest lists it as dropped, and it cannot be dropped while another enabled plugin reads it.
- Every refusal names the plugin and the component and leaves the instance as it was.

## Consequences

A compatible dependent changes first or in the same set, like the contract rule. The version numbers are plain integers; there is no range negotiation.
