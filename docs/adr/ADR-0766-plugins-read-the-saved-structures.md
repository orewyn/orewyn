# ADR-0766. Plugins read the saved structures

## Context

A plugin that serves `/place template` reads the templates of the vanilla data and of data packs, but had no way to the structures that structure blocks saved. Those are files of the world, and the ones that redstone saves are only in memory.

## Decision

The host contract `host:structures/saved` gives the bytes of the structure file of an ID, with the permission `host:structures/read`. A structure that redstone saved is written to the same form from memory. The call needs no world, so a generator copy and a job make it too.

## Consequences

- The plugin gets the file, not a parsed structure, and reads it with the reader that it uses for data pack structures.
- It answers only what a block saved, from the folder of the default world. Data pack and vanilla structures stay with `host:data-packs` and `host:vanilla-data`.
- Each part of over 1 MiB reads the file again, and a save between two parts gives a mix. A job can meet this; a call on the tick cannot.
- A replay reads the files as they are when it runs, not as they were when it was recorded.
