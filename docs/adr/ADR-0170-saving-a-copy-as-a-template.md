# ADR-0170. Saving a copy as a template

## Context

A map built or changed in a copy must be kept. The path comes from a plugin, so it must not reach other files.

## Decision

- The call is `save-template(world, id, path)`, with its own permission `host:templates/write`, and only for a copy of a template.
- `path` is relative, has no `..`, and must not exist or be an empty folder, so a save never overwrites a world.
- The template holds the chunks of the source template and the chunks that the copy changed or made, in the source template's format ([ADR-0236](ADR-0236-templates-in-every-storage-format.md)). The save runs as a pool job and the tick waits for it.
- The new template can be used by its ID from the next tick. It is not kept across a restart unless the admin adds it to the config.

## Consequences

A plugin with the permission can create files under the working folder of the instance, and nothing else. A large save makes one tick long.
