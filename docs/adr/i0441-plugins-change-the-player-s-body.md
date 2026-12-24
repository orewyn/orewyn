# i0441. A plugin reads and changes a player's body

Status: accepted

## Context

Plugins had the player events and their own entities, but could not heal, feed, give an effect, set a level or launch a player.

## Decision

- **Two host contracts, `host:players/state` and `host:players/change`.** Reads are apart from changes, so an admin approves them apart and decide may read. `host:players/read` stays the permission of the `host:player/*` components.
- **Values cross as text**, as in `host:clients`, because contract values have no floats or records.
- **Reads answer from the directory** as of the start of the tick. Changes are queued like every `host:clients` change and skip the dead.
- **Attributes are base values from a fixed list**: those the client moves by, and `max_health`. The server enforces no other attribute, so a plugin cannot set one that would do nothing or that the server would contradict. A read gives the base value; effects and items add to it.
- **Base values live with the player's session.** They outlast a death and a change of world, as vanilla base values do, and are not saved.
- **A launch replaces the velocity, at most 3.9 blocks per tick on each axis.** Movement validation refuses more than 10 blocks in a tick, so a launch needs no exemption from it.

## Consequences

- A vanilla kill raises no damage event when a plugin sets health to 0.
- A speed or jump value large enough to move more than 10 blocks in a tick is set back, as a large vanilla effect level is.
- A further attribute needs its server rule first.
