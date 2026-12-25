# i1095. Advancements and statistics travel in the player file

Status: accepted

## Context

A player who switches instance keeps their advancements and statistics ([#1095](https://github.com/orewyn/orewyn/issues/1095)). A standalone instance keeps them in two JSON files beside the player file. The service holds one value for each player, with one writer at a time ([ADR i1094](i1094-a-game-instance-holds-its-players.md)).

## Decision

- The value of `player/<uuid>` holds both files as they are, in the byte arrays `orewyn:advancements` and `orewyn:statistics` of the player file. A byte array, because an NBT string ends at 65,535 bytes. The claim, the outbox and the release of the player cover them too.
- A game instance of a cluster reads and writes them there and no longer in its world folder, also when the world is read-only, as for the rest of the player.
- What the service's value lacks is taken from the local files of the default world at the claim, so that joining a cluster, or an upgrade from a version that kept them local, loses nothing.

Keys of their own in the service were rejected: three claims and releases for each join, and three values that a crash could leave at different saves.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: unchanged, a player file of 3 MiB, which now holds the two files.
- Cost to a peer: unchanged, one claim and one value for each player.
- Silence: unchanged.
- Panics: statistics that cannot be read count from nothing, and advancements that cannot be read are not loaded or written over, as for local files.
- Default: nothing to configure.
- Logs: UUIDs and errors.
- No new queue.

## Consequences

- Each save of a held player unpacks and packs the value once for the player and once for the advancements.
- A very large advancement file counts towards the 3 MiB limit of a player.
- A server that joins a cluster keeps the advancements and statistics of the first instance that each player joins.
