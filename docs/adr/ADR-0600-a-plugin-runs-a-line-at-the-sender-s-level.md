# ADR-0600. A plugin runs a line at the level of the operator who typed its command

## Context

A plugin command such as a chain of `execute` must be able to ban or op for an operator who may.

## Decision

- A line that a plugin runs ([ADR-0567](ADR-0567-a-plugin-runs-a-command.md)) has level 2 at most, except as follows.
- When a player of level 3 or 4 types a command of a plugin, the instance notes the tick, the plugin, the player and the level. A line that this plugin runs for this sender in this tick has that level at most, and no more than the player has when it runs.
- The number of a waiting command gives its level only to the plugin whose command it is and for the sender of that command.
- The plugin passes nothing new: the level is that of the source, as `execute` keeps it.
- The note is one entry for each typed plugin command of an operator and is dropped in a later tick.

## Consequences

- A line run in a later tick, from a task, a saved source or another player's command, has level 2 at most.
- Within the tick the plugin, not the instance, keeps one player's source apart from another's: a plugin that runs the line of a player below level 3 with the sender of the operator gets the operator's level. The permission `host:commands/run` is the trust that this takes.
