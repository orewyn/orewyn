# ADR-0168. Templates are declared in config and open read-only

## Context

Many temporary worlds are made from templates that no copy may change, and an admin must know what is loaded and how big it is.

## Decision

- A template is declared by the admin, in `[templates."namespace:name"]` with `storage`, `path` and `preload`. `templates.max-chunks` (default 4096) limits each template. A plugin does not declare templates.
- A template's storage opens read-only. A storage that cannot refuses, and the start stops. `vanilla:anvil` opened read-only creates no folder or file, takes no `session.lock` and refuses saves.
- A read-only open never upgrades: a template that an older version saved is refused. Load it once as a world to upgrade it.
- The size limit counts the stored chunks, without decoding them. A template over the limit stops the start, with its size and the limit.
- A stored chunk below status `full` is not part of the template. A `full` chunk with no light gets full sky light.
- With `preload = true` every chunk loads at start; otherwise a chunk loads on first use and stays shared. Templates stay until shutdown.

## Consequences

Templates cannot corrupt their source, and their memory is known in advance. Adding a template needs a restart, except for one saved at run time ([ADR-0170](ADR-0170-saving-a-copy-as-a-template.md)). The size limit counts proto-chunks too.
