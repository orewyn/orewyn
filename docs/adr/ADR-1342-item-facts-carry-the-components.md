# ADR-1342. The facts of an item carry its components

## Context

Four vanilla advancements ask for a component of a stack: its enchantments, its damage, its name, its banner patterns or whether a jukebox plays it. The kernel told advancements only the name and the count.

## Decision

A `DeedItem` carries the damage and the changed components of its stack. The instance lays them over the defaults that the item table knows (the durability and the song), and gives them to the condition as their stored NBT. A predicate reads only the components whose stored form is the one that a predicate writes: the rest stay unsupported, so a pack that asks for one is refused instead of never being earned.

## Consequences

- A default `item_name` and an empty default list are not in the facts, so a predicate on one is false. The default components of the item reports, which the `clear` command reads, are the upgrade path.
- A further component is one more name in the compiler, after a check of its stored form.
