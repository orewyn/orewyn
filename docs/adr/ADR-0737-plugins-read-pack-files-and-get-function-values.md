# ADR-0737. Plugins read the files of data packs by path and get what functions return

## Context

[ADR-0708](ADR-0708-data-packs-give-what-vanilla-reloads.md) lets a plugin read any file of the data packs. A plugin that provides `function` also needs the value that a function returns, and `host:commands/run` answered 1 for every function that ran.

## Decision

- `host:data-packs/files`, under `host:data-packs/read`, lists folders under `data/`, counts the packs that give a file and reads the file of one of them in parts. It reads bytes and parses nothing, so it serves every kind, also one that the core does not know.
- A plugin gets every copy, not only the winner, because tags add up.
- It needs no world, so a generator copy and a job read too.
- Running a function stays `host:commands/run`. The result of a line with a tag is the sum of what the functions that the line itself calls return, as `execute store result` adds them. Without a returned value it is as before. Such a line runs its functions before its answer, also inside a function.

## Consequences

- A plugin cannot read `pack.mcmeta` or any file outside `data/`.
- A file is at most 16 MiB. A link that leaves its pack is not followed for a plugin.
- The core does not yet test a predicate or apply an item modifier for a plugin, or show a dialog from its file.
- A change on disk needs a restart, until a reload reads the packs again.
