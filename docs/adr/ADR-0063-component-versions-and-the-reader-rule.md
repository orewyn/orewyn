# ADR-0063. Version component layouts and check their readers

## Context

Other plugins read a component by position and size, so a silent layout change corrupts them.

## Decision

A component definition has a `version` (default 1) and a `size`. A query declares the version it reads per component (`read-versions`, default 1), and a manifest lists components it no longer defines under `dropped-components`. A reload refuses:

- a changed size with the same version;
- a lower version;
- a higher version with no migration from the live one ([ADR-0064](ADR-0064-migrations-on-column-copies.md));
- a version change while another enabled plugin reads the old version, unless that reader is in the same set and declares the new one;
- a component that disappears and is not listed as dropped, or is dropped while another enabled plugin reads it.

Each refusal names the plugin and the component and leaves the instance as it was.

`ponytail:` the layout is compared by size only. Upgrade path: a layout hash if layouts get fields.

## Consequences

A dependent changes first or in the same set.
