# i1733. A plugin reads who is online, and the seed and age of a world

Status: accepted; follows [i1543](i1543-plugin-commands-run-where-they-stand.md)

## Context

`/say` and `/me` speak to everyone, `/seed` answers with the seed and `/time query gametime` with the ticks a world has run. A plugin could do none of these: it had to keep a list of players from join events, which a hot reload loses.

## Decision

- `host:players/state` `online` gives every player of the instance as packed handles, since a contract cannot return a list of handles. The SDK calls it `ctx.online_players`.
- `host:worlds/read` `seed` and `game-time` give the seed of a world and the ticks it has run (issues #1741 and #1756). The SDK calls them `ctx.seed` and `ctx.game_time`.

## Consequences

- A plugin with `host:worlds/read` can read the seed, from which terrain and ores can be worked out. An admin who does not want that does not grant it.
- The security questions ([standards](../design/security.md)): each import takes at most one world handle; `online` returns 8 bytes for each player, bounded by the player limit; no packet, key, queue or listener; nothing is logged.
