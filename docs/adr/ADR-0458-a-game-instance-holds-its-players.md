# ADR-0458. A game instance holds its players in the cluster service

## Context

A player keeps inventory and position across a switch, a killed instance loses or doubles nothing that was saved, and a join during an outage is refused. The kernel reads and writes players through `PlayerStore` without waiting.

## Decision

- A game instance with `cluster.service` keeps the key `player/<uuid>` ([ADR-0457](ADR-0457-the-service-hands-a-key-to-one-instance.md)). Its value is the whole player file of the vanilla format, so unknown keys and plugin values travel with it.
- The instance claims the player before the join reaches the kernel, which reads the claimed value from memory. A player held elsewhere is asked for again for up to 40 seconds, longer than a lost instance keeps its keys.
- Saves and the release go to the outbox in order, the release after the last save. A save that the outbox refuses is tried again, and the player is not released before.
- A login is refused while the service is not linked, before a switching player leaves where they are. A join whose claim fails is kicked with the reason.
- The outbox file notes each player that may be held. After a crash, or a claim without an answer, the instance claims the player again and releases it.
- A stop releases every player, waits up to 5 seconds for the service and ends the link last.
- A player unknown to the service starts with the local player file of the default world.
- A player file from the service is at most 3 MiB and decompresses to at most 256 MiB. Data that cannot be read refuses the join and is not written over. Logs hold UUIDs, instance names and errors, no player data.
- Each held player has its latest save and at most one release waiting.

## Consequences

- A switch shows the loading screen until the old instance has released the player.
- A lost instance keeps its players for 25 seconds, and its unsent saves are refused once another takes them.
- The service's value wins over a stale local file.
- Plugins read the stored values of online players only.
