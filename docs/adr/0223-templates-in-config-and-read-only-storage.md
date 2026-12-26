# 0223. Templates are declared in config and open read-only

Status: accepted

## Context

The temporary worlds milestone creates temporary worlds from templates: Anvil worlds that many copies share and that no copy may change. An admin must know what is loaded and how big it is.

## Decision

- A template is declared by the admin, in `[templates."namespace:name"]` with `storage`, `path` and `preload`. `templates.max-chunks` (default 4096) limits each template. A plugin does not declare templates.
- A template opens through `orewyn:world-storage/api` 0.2.0: `open` has a read-only flag, and `stored` lists the chunks. A provider that cannot open read-only refuses, and the start stops. `vanilla:anvil` opened read-only creates no folder or file, takes no `session.lock` and refuses saves.
- A read-only open never upgrades: a template that an older version saved is refused, because upgrading writes the files. Load it once as a world to upgrade it.
- The size limit counts the stored chunks, without decoding them. A template over the limit stops the start, with its size and the limit.
- A stored chunk below status `full` (the proto-chunks at the edge of a vanilla world) is not part of the template. A `full` chunk with no light gets full sky light.
- With `preload = true` every chunk loads at start; otherwise a chunk loads on first use and stays shared. `ponytail:` templates stay until shutdown. Upgrade path: unload a template that no copy uses after a delay.

## Consequences

Templates cannot corrupt their source, and their memory is known in advance. Adding a template needs a restart, except for one saved at run time ([ADR 0221](0221-saving-a-copy-as-a-template.md)). The size limit is a little generous for vanilla worlds, because it counts proto-chunks too.
