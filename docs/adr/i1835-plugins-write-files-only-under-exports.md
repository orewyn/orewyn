# i1835. Plugins write files only under `exports/`

Status: accepted

## Context

`export-world` ([ADR 0631](0631-exporting-and-writing-worlds.md)) and `save-template` ([ADR 0225](0225-saving-a-copy-as-a-template.md)) accepted any relative path without `..` that held nothing. A plugin could create `plugins/z.wasm`, and every later start failed on it, also after the plugin was removed.

## Decision

- Both calls accept only a path under `exports/` in the working folder of the instance, such as `exports/spawn.schem`. The folder name is fixed.
- Plugin packages and recordings are read with a size limit: 256 MiB for a package, 1 GiB for a recording that `orewyn replay` reads.

Rejected: refusing the plugin, data, world and cache folders. The list has to grow with every file that the instance reads at start, and a folder that is missing from it opens the flaw again.

Rejected: resolving every path inside `exports/` without saying so. A plugin would pass `templates/arena` and the admin would find nothing there.

## Consequences

A plugin that wrote elsewhere must change its paths. A config that names a saved template writes the path with `exports/`. The admin must not put the plugin folder, a world or a data folder inside `exports/`.
