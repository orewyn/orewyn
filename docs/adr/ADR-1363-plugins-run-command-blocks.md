# ADR-1363. A plugin runs command blocks, and the instance keeps nothing of their screen

## Context

Command blocks and their minecart are vanilla behaviour that [plugins bring](../design/core.md#the-line). A plugin already writes blocks, block entities and entity data and runs commands, but it cannot hear what a player sets on their screens, and it cannot read what a command said.

## Decision

The instance does the part that the client fixes. A click of an operator in creative mode opens the screen of a command block with its block entity, while a plugin watches. What they set is raised as `orewyn:player/set-command`, after the instance refused everyone else, and the instance applies none of it. The plugin writes the block or the cart and runs the command with the calls that it has. The answer of `host:commands/run` also carries the last message of the line, for `LastOutput`. The instance reads `SuccessCount` for comparators and detector rails, and shows `Command` and `LastOutput` of a cart to its clients. It spawns, saves, dispenses and breaks the cart as it does the other carts.

## Consequences

Without such a plugin a command block does nothing and keeps its data. A plugin decides when a command runs, so it also provides redstone, repeat, chains and powered activator rails. The output is one plain text, the last message of the line, not a component with its translation. A plugin with `host:blocks/write` or `host:nbt/write` can write any command into a block or a cart, so a plugin that runs stored commands trusts those plugins, at level 2.
