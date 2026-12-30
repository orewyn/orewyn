# ADR-3159. `grow-tree` is a hook, and growth answers its caller

## Context

`grow-tree` ran the rule of the core also where a plugin had claimed the sapling, so it would do nothing once the core's growth leaves ([ADR-1693](ADR-1693-claimed-blocks-raise-block-events-and-hear-bone-meal.md) gave bone meal a hook, not trees). Neither `bone-meal` nor `grow-tree` of `host:blocks/write` told the caller when nothing grew.

## Decision

- `grow-tree` is a hook that a plugin claims like any other. It is apart from `bone-meal`: one dose may fail by chance, and this asks for the whole tree at once.
- `bone-meal` and `grow-tree` of `host:blocks/write` return a ticket. After the end of the tick the caller hears whether the block took it. The host cannot say at the call, because the call may follow a write of the same block that has not happened yet.

## Consequences

A plugin that claims `bone-meal` but not `grow-tree` of a sapling leaves the tree to the core. The answer says `false` for a block without a rule, a tree without room and a chunk that is not loaded, without saying which. A change that a plugin cancels later still counts as taken. `Ctx::bone_meal` and `Ctx::grow_tree` return a `Ticket`, so a plugin that returned their result as its own `Result<(), Error>` must drop the ticket.
