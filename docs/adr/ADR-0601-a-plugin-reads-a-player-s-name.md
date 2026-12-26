# ADR-0601. A plugin reads the name of an online player

## Context

A player argument of a plugin command is a handle, and commands name their targets in the answer.

## Decision

- `host:players/state` `name` takes a player handle and gives the name of an online player, at most the 16 characters that the player joined with. The SDK calls it `ctx.player_name`.
- The arguments of a command stay handles. Every plugin that has a handle can read the name, not only in a command.

## Consequences

A command that names its targets needs `host:players/state`.
