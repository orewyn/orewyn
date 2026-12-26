# ADR-0459. Advancements and statistics travel in the player file

## Context

A player who switches instance keeps advancements and statistics, which a standalone instance keeps in two JSON files. Keys of their own in the service would mean three claims a join and three values that a crash could leave at different saves.

## Decision

- The value of `player/<uuid>` ([ADR-0458](ADR-0458-a-game-instance-holds-its-players.md)) holds both files as they are, in the byte arrays `orewyn:advancements` and `orewyn:statistics` of the player file, because an NBT string ends at 65,535 bytes. The claim, outbox and release cover them.
- A game instance of a cluster reads and writes them there, not in its world folder, also when the world is read-only.
- What the service's value lacks is taken from the local files of the default world at the claim.
- Statistics that cannot be read count from nothing, and advancements that cannot be read are not loaded or written over, as for local files.

## Consequences

- A large advancement file counts towards the 3 MiB limit of a player.
- A server that joins a cluster keeps the advancements and statistics of the first instance that each player joins.
