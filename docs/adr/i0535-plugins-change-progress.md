# i0535. Plugins change statistics and advancements, and a completion is an event

Status: accepted

## Context

A minigame rewards a player with an advancement, reads and raises a statistic, hears when either changes and shows a toast of its own. Bukkit has these. The progress of a player lives in the kernel, and a plugin's read answers during a tick without a copy of it.

## Decision

- Two host contracts, `host:progress/read` and `host:progress/write`, each with a permission of its name. They are a package of their own, so that no other contract changes its version.
- The counters and the progress of an online player are shared between the kernel and the client directory. A read locks one of them; nothing is copied each tick.
- A change applies after the plugin calls of the tick, as other changes of a player do. A grant goes through the same path as a deed: rewards and chat message included.
- `orewyn:advancement/done` is raised in the next tick for every completion, recipe advancements too. A cancel stops the chat message only, as with Paper's event; the rewards are already given. Without a listener the message goes out at once.
- `orewyn:advancement/revoke` is raised for a plugin's revoke, `orewyn:statistic/change` for each counted change. Distances and counters of time change in every tick and raise nothing, as Paper leaves them out.
- A toast is an advancement that appears completed and is removed in the next packet, so the vanilla client draws it and keeps nothing.

The [six questions](../design/security.md#before-you-merge-a-change):

- **test** (`crates/orewyn/tests/it/plugins_progress.rs`): a statistic must be one that the registry report names, so a plugin cannot grow a player's file with keys of its own; an unknown advancement, criterion or item is refused.
- **review**: a toast's title is at most 256 bytes; the host calls count against the plugin's limits as other calls do.
- **review**: no work waits: a change is queued like every other request of a plugin.
- **review**: no input is read from outside bytes; the payloads are the host's own.
- **review**: nothing is on by default: both permissions must be requested and approved.
- **review**: no secret is read or logged; a refused change logs the advancement's name.

## Consequences

A read in the tick of a change sees the old value. An advancement that a plugin added can be read from the tick after. With a listener, the chat message of a completion comes one tick later.
