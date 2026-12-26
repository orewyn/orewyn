# ADR-0612. Plugins write files only under `exports/`

## Context

A plugin names the path of an export and of a saved template. A file that a plugin puts where the instance reads one, such as a package in the plugin folder, can stop every later start, also after the plugin is removed.

## Decision

- `export-world` and `save-template` accept only a path under `exports/` in the working folder of the instance, such as `exports/spawn.schem`, without `..` and holding nothing yet. The folder name is fixed. This replaces the path rule of [ADR-0170](ADR-0170-saving-a-copy-as-a-template.md) and [ADR-0230](ADR-0230-exporting-and-writing-worlds.md).
- A plugin package is read up to 256 MiB and a recording that `orewyn replay` reads up to 1 GiB.

Rejected: refusing the plugin, data, world and cache folders, because the list has to grow with every file that the instance reads, and a folder missing from it opens the flaw again. Rejected: resolving every path inside `exports/` without saying so, because an admin would look for the file at the path that the plugin named.

## Consequences

A plugin writes nowhere else, and a config that names a saved template writes the path with `exports/`. The admin must not put the plugin folder, a world or a data folder inside `exports/`.
