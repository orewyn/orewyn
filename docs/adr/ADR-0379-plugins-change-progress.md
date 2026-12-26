# ADR-0379. Plugins change statistics and advancements, and a completion is an event

## Context

A minigame rewards a player with an advancement, reads and raises statistics, hears when either changes and shows toasts of its own.

## Decision

- Two host contracts, `host:progress/read` and `host:progress/write`, each with a permission of its name, in a package of their own.
- The counters and the progress of an online player are shared between the kernel and the client directory, so a read locks one of them and nothing is copied each tick.
- A change applies after the plugin calls of the tick. A grant goes through the same path as a deed, rewards and chat message included.
- `orewyn:advancement/done` is raised in the next tick for every completion, recipe advancements too. A cancel stops the chat message only; the rewards are already given. Without a listener the message goes out at once.
- `orewyn:advancement/revoke` is raised for a plugin's revoke, `orewyn:statistic/change` for each counted change. Distances and counters of time change in every tick and raise nothing.
- A toast is an advancement that appears completed and is removed in the next packet.
- A statistic must be one that the registry report names, so a plugin cannot grow a player's file with keys of its own; an unknown advancement, criterion or item is refused. A toast's title is at most 256 bytes. Both permissions must be requested and approved. No secret is read or logged; a refused change logs the advancement's name.

## Consequences

A read in the tick of a change sees the old value. An advancement that a plugin added can be read from the tick after. With a listener, the chat message of a completion comes one tick later.
