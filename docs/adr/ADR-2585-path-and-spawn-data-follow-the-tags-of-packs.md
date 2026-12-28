# ADR-2585. The path and spawn data follow the block tags of the packs

## Context

Vanilla decides what a block is to pathfinding and to spawning partly by block tags. The extraction computes both with the server's classes before it knows any data pack ([ADR-0725](ADR-0725-the-tags-of-packs-are-resolved-once.md), [ADR-2314](ADR-2314-core-rules-follow-the-tags-of-packs.md)).

## Decision

The extraction computes the path and spawn reports with every block tag empty. The instance applies the merged block tags when it reads them, by the same order of rules as vanilla.

## Consequences

- A new tag rule of vanilla's pathfinding or spawning is added by hand where the instance applies the tags.
- The fluid tags stay vanilla's: the reports are computed with them.
