# ADR-2642. Plugins get the members of a tag in vanilla's order

## Context

`tag` of `host:registry/read` answered the members sorted by name. Vanilla holds them in the order of the tag files, and a plugin that draws from a tag picks by position, so it drew another block than vanilla.

## Decision

`tag` answers the members in the order of the tag files, pack after pack, with a nested tag in its place and each member once. No new host import and no new signature.

## Consequences

The order is part of the answer: a data pack that only reorders a tag changes what a plugin draws. A plugin that needs names sorted sorts them itself.
