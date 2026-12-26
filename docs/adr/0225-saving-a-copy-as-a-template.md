# 0225. Saving a copy as a template

Status: accepted. The format of the saved copy is decided by [0662](0662-templates-in-every-storage-format.md).

The path rule is narrowed to `exports/` by [ADR i1835](i1835-plugins-write-files-only-under-exports.md).

## Context

A map built or changed in a copy must be kept. The path comes from a plugin, so it must not reach other files.

## Decision

- The call is `save-template(world, id, path)`, with its own permission `host:templates/write`, and only for a copy of a template.
- `path` is relative, has no `..`, and must not exist or be an empty folder, so a save never overwrites a world.
- The copy is written as a `vanilla:anvil` world: the chunks of the template and the chunks that the copy changed or made. `ponytail:` the save runs as a pool job and the tick waits for it. Upgrade path: a job that outlives the tick.
- The new template can be used by its ID from the next tick. It is not kept across a restart unless the admin adds it to the config.

## Consequences

A plugin with the permission can create folders under the working folder of the instance, and nothing else. A large save makes one tick long.
