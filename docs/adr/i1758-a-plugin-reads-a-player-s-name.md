# i1758. A plugin reads the name of an online player

Status: accepted; follows [i1543](i1543-plugin-commands-run-where-they-stand.md)

## Context

A player argument of a plugin command is a handle. Vanilla's commands name their targets in the answer, and a plugin could do that only by keeping names from join events.

## Decision

- `host:players/state` `name` gives the name of an online player, from the player's client row. The SDK calls it `ctx.player_name`.
- The arguments of a command stay handles. The name is read when it is used, by every plugin that has a handle, not only in a command.

## Consequences

- A command that names its targets needs `host:players/state`.
- The security questions ([standards](../design/security.md)): the import takes a player handle and returns at most the 16 characters of the name that the player joined with; no packet, key, queue or listener; nothing is logged.
