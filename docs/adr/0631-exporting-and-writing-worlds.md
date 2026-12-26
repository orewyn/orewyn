# 0631. Exporting worlds and writing stored chunks

Status: accepted

The path rule is narrowed to `exports/` by [ADR i1835](i1835-plugins-write-files-only-under-exports.md).

## Context

A plugin that edits worlds, such as a map editor, must keep what it changed, reach chunks that no player is near, and hand a world or a part of it to other tools. Plugins never open files themselves.

## Decision

- One contract, `host:storage/write`, with the permission `host:storage/write`: `save-world`, `set-stored-blocks`, `export-world` and `export-status`.
- A world is written only if it has `storage` and is not `read-only`. Temporary worlds are never written.
- `set-stored-blocks` loads the stored chunks and their neighbours, which light needs, into the world, writes as `host:blocks/write` does, and lets them unload, saved, after `worlds.unload-delay`. A plugin reaches at most 64 chunks in one tick.
- An export reads the stored chunks with the loaded ones laid over them, and is written on a thread of its own with the server's storage providers, through the converter. `schem` is written by `orewyn-cooper`, from a box. Any world can be exported, read-only and temporary ones too.
- The path follows the rule of [ADR 0225](0225-saving-a-copy-as-a-template.md): relative, no `..`, and nothing there yet.
- A plugin polls `export-status`. A plugin runs one export at a time.

Rejected: a flag on `host:blocks/write`, which would change what a permission that is already granted can do. Rejected: returning the file's bytes to the plugin, because a world does not fit in one call. A plugin that needs the bytes of a small box builds the schematic itself with `cooper`.

## Consequences

A plugin with the permission can create files under the working folder of the instance and change stored chunks. Loading for a stored write, and copying the loaded chunks for an export, take tick time. An export that runs when the instance stops is lost. A replay writes no files, so an export fails in it. A schematic holds the entities of its box ([ADR i0660](i0660-schematics-hold-entities.md)).
