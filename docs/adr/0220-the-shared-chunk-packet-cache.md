# 0220. The edge encodes a shared chunk once

Status: accepted

## Context

Copies of one template show the same chunks to many players. Encoding the same chunk for each player wastes time.

## Decision

- The edge keeps each encoded chunk packet in a cache keyed by the address of the shared chunk object, with a weak reference to it. A hit needs the weak reference to be alive and at that address, so a reused address never gives stale bytes.
- A write copies the chunk ([ADR 0219](0219-copy-on-write-chunks.md)), so a changed chunk is a new object with its own entry. Dead entries are removed from time to time.
- `ponytail:` the cache is per chunk, not per light state. Upgrade path: none needed until light updates in 0.2.1.

## Consequences

One encode serves every player of every copy, and of persistent worlds too. The cache holds packet bytes while the chunk lives.
