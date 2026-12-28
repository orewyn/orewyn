# ADR-0781. Plugins give and take the recipes of a player's book

## Context

Vanilla's `recipe give` and `recipe take` change what a player's recipe book shows ([#1736](https://github.com/orewyn/orewyn/issues/1736)). A plugin could change the instance's recipes, but not a player's book.

## Decision

- `host:progress/write` gets `give-recipe` and `take-recipe`, under its own permission: an unlocked recipe is part of how far a player is, and `host:recipes/write` changes the recipes of everybody.
- A call names one recipe, or `*` for every one, as the command does. The command and the plugin call find names and apply them with the same code.
- A name that the book does not show is refused. The change applies after the plugin calls of the tick.

## Consequences

A recipe that a plugin added can be given from the tick after. Stonecutting, smithing and campfire recipes cannot be given, as the book does not show them ([ADR-0287](ADR-0287-the-recipe-book.md)). Each given recipe is one call and one packet; only `*` is sent as one. A plugin cannot read which recipes a player has.
