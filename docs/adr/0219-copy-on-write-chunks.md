# 0219. A copy shares its template's chunks until it writes them

Status: accepted

## Context

A hundred copies of one template must cost little more memory than one, and a copy must start within one tick.

## Decision

- A template chunk is immutable and held by reference count (`Arc<Chunk>`). A copy holds the same object. The first write to a chunk copies only that chunk.
- A chunk of a copy comes from its own changes, then the template, then the generator that the copy was created with. Without a generator, a chunk outside the template is empty. A copy with a generator is lit by `vanilla:lighting` when it is linked.
- A generator named at run time is a native one, such as `vanilla:overworld`, or a plugin generator that a configured world already names, because plugin generators are bound at start. `ponytail:` upgrade path: bind a generator when the first copy names it.
- Blocks of a copy change through the one write path of the kernel. A plugin write to a copy first loads the template chunks that it needs.
- Unchanged chunks of a copy unload after `worlds.unload-delay`, because the template or the generator gives them again. Written chunks stay. A copy never saves.

## Consequences

Creating a copy does no chunk work, and its memory grows with the chunks it writes and views, not with the template size. A write costs one chunk copy.
