# i1528. Plugins read the vanilla data

Status: accepted

## Context

A generator or a loot plugin needs the tags, noise settings, structure templates and loot tables of vanilla. Mojang data cannot be put in a package ([ADR 0012](0012-vanilla-data-not-committed.md)), and no host contract gave a plugin the files that the instance has.

## Decision

`host:vanilla-data/files`, with the permission `host:vanilla-data/read`, gives `list`, `size` and `read` of the files of `data/vanilla/<version>`.

- A path is made of plain names only. It is resolved with its links, and what it gives must still be inside the folder.
- `read` answers with at most 1 MiB from an offset.
- The host keeps at most 128 MiB of files, for all plugins together. A file that no longer fits is read from disk for each part.
- Data of another extraction is refused, as the instance refuses it ([ADR i0698](i0698-stale-vanilla-data-is-refused.md)).
- The contract needs no world, so it is linked in a job too, and a decide handler may call it.

## Consequences

A plugin that replaces a vanilla part reads what the part reads. The files are those of the extraction, so a change to the extraction can change what a plugin finds. Each copy of a generator has its own memory for what it parses; the host's copy of a file is shared. A read of a large file that is not yet kept takes the time of the disk in the call that asks.
