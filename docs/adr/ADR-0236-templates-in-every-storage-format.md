# ADR-0236. A saved copy of a template has the format of its template

## Context

A template names the storage that reads it ([ADR-0168](ADR-0168-templates-in-config-and-read-only-storage.md)), so a Polar or Slime file can be one.

## Decision

The kernel saves a copy with the storage of the template that the copy came from, not always as an Anvil world. The rules for the path are those of [ADR-0170](ADR-0170-saving-a-copy-as-a-template.md).

## Consequences

`path` names a folder for Anvil and a file for Polar and Slime. A Polar template keeps no spawn point, so a copy of a saved one has the spawn point of the default world unless the plugin gives one. `orewyn convert` changes the format of a saved template.
