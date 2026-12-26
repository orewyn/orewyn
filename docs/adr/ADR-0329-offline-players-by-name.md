# ADR-0329. Offline players are looked up beside the tick, and the answer is an input

## Context

In online mode only Mojang knows the ID of a player who has not joined. `op`, `ban` and `whitelist add` need it without holding the tick, and a replay has no network.

## Decision

- The kernel asks a `Directory` and ends the command without a word. The answer is taken at a later tick, recorded as the input `looked`, and the command line runs again with it, at the sender's level of that moment. A replay reads the answer from the recording.
- The directory reads vanilla's `usercache.json` (the last 1000 players, each for a month) and else asks the `getByName` endpoint of the services discovery document. The kernel never reads the cache itself, so the cache too reaches it only as an input.
- At most 8 lookups wait. An RCON client gets its answer when the lookup ends. A player who has left hears and changes nothing.
- The management protocol keeps to the players who are online or listed.

Resolving the name in the instance before the line reaches the kernel would need a second command parser.

## Consequences

A lookup takes at least one tick, also for a cached player. A command that needs a name must get it from `State::away`, which gives the player or says that the command runs again.
