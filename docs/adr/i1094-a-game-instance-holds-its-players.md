# i1094. A game instance holds its players in the cluster service

Status: accepted

## Context

A player keeps their inventory and position when they switch instance, a killed instance loses or doubles nothing that was saved, and a join during an outage is refused ([cluster services milestone](../milestones/cluster-services.md)). The service hands a key to one instance at a time ([ADR i1093](i1093-the-service-hands-a-key-to-one-instance.md)). The kernel reads and writes players through `PlayerStore`, without waiting.

## Decision

- A game instance with `cluster.service` keeps the key `player/<uuid>`. Its value is the player file of the vanilla format, whole, so keys that orewyn does not know and the values of plugins travel with it.
- The instance claims the player before the join reaches the kernel, and the kernel reads the claimed value from memory. A player held by another instance is asked for again for up to 40 seconds, longer than a lost instance keeps its keys.
- Saves and the release go to the outbox in order. The release follows the last save, so the next holder reads it. A save that the outbox refuses, such as a full one, is tried again, and the player is not released before.
- A login is refused while the service is not linked, before a switching player leaves where they are. A join whose claim fails is kicked with the reason.
- The outbox file notes each player that may be held. After a crash, or a claim without an answer, the instance claims the player again and releases it.
- A stop releases every player and waits up to 5 seconds for the service, and ends the link last.
- A player unknown to the service starts with the local player file of the default world, so joining a cluster loses nothing.
- Advancements and statistics travel in the same value ([ADR i1095](i1095-advancements-and-statistics-in-the-player-file.md)).

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: a player file of 3 MiB from the service, decompressed to 256 MiB at most by the reader of player files.
- Cost to a peer: one claim for each join. A player who reconnects over and over costs as many claims as logins, which are limited by address.
- Silence: a claim waits 10 seconds, a join 40 seconds in all, a stop 5 seconds.
- Panics: data that cannot be read refuses the join and is not written over.
- Default: nothing to configure.
- Logs: UUIDs, instance names and errors. No player data.
- Nothing is queued: each held player has its latest save and at most one release waiting, so memory follows the players held.

## Consequences

- A switch shows the loading screen until the old instance has released the player.
- A lost instance keeps its players for 25 seconds, and its unsent saves are refused once another takes them.
- A player saved in the service and a stale local file can differ; the service wins.
- Plugins read the stored values of online players only, as before.
