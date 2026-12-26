# ADR-0340. A plugin reads and changes a player's body

## Context

Plugins need to heal, feed, give effects, set levels and launch players.

## Decision

- **Two host contracts, `host:players/state` and `host:players/change`.** Reads are apart from changes, so an admin approves them apart and decide may read. `host:players/read` stays the permission of the `host:player/*` components.
- **Values cross as text**, because contract values have no floats or records.
- **Reads answer from the directory** as of the start of the tick. Changes are queued like every `host:clients` change and skip the dead.
- **Attributes are base values from a fixed list**: those the client moves by, and `max_health`. The server enforces no other attribute, so a plugin cannot set one that would do nothing or that the server would contradict. A read gives the base value; effects and items add to it.
- **Base values live with the player's session.** They outlast a death and a change of world, and are not saved.
- **A launch replaces the velocity, at most 3.9 blocks per tick on each axis.** Movement validation refuses more than 10 blocks in a tick, so a launch needs no exemption from it.

## Consequences

A kill raises no damage event when a plugin sets health to 0. A speed or jump value that moves a player more than 10 blocks in a tick is set back.
