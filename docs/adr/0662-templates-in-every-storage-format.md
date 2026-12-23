# 0662. Templates in every storage format

Status: accepted

## Context

A template names the storage that reads it ([0223](0223-templates-in-config-and-read-only-storage.md)), so a Polar or Slime file can be one. [0225](0225-saving-a-copy-as-a-template.md) says that a copy is saved as a `vanilla:anvil` world, but the kernel writes it with the storage of the template that the copy came from.

## Decision

A saved copy has the format of its template. This replaces the Anvil bullet of 0225; the rules for the path stay. A minigame that ships Polar arenas gets Polar arenas back, and the kernel needs no storage of its own for saving.

## Consequences

`path` names a folder for Anvil and a file for Polar and Slime. A Polar template keeps no spawn point, so a copy of a saved Polar template has the spawn point of the default world unless the plugin gives one. To change the format of a saved template, use `orewyn convert`.
