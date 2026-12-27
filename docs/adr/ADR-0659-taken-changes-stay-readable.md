# ADR-0659. What the kernel has taken stays readable until a view shows it

## Context

Plugins will ask for changes while the kernel takes in the ones before ([ADR-0590](ADR-0590-plugin-threads-come-before-held-acts.md)). Between the take and the publication of a view, a change is in neither the queue nor the view.

## Decision

- A taken value of a world, chunk, block, player or entity is kept in a layer beside the view. `host:data` reads it over what the view holds, and checks further writes against it. The layer applies the writes in the order in which the kernel does.
- A view holds the layer that was current when it was the newest. The publication of a tick starts a new one, so a kept view does not lose a value that it showed. It does not see what is taken after that publication. The values of players are not in a view, so they are read with the current layer.
- A reserved world, saved world or chunk ticket stays reserved until the same publication.
- The limits that a plugin has for a tick are counted as it asks. A take in the middle of a tick leaves them as they are.

## Consequences

- This adds to [ADR-0578](ADR-0578-plugins-read-a-published-view.md): two reads of one value in one call can differ, when the kernel takes a write in between. A write still never shows before the kernel takes it.
- A value that the kernel then refuses, for example for an entity that is gone, is read until the next publication.
- A plugin in step with the tick now reads its write to a chunk or an entity later in the same tick, after the kernel has taken it. Before, it read the old value until the end of the tick, and a counter that it added to lost a count. A recording of such a plugin replays with other digests.
- A replay of plugins beside the tick has to record what a read found in the layer, as for all that it reads beside the views ([ADR-0653](ADR-0653-a-recording-keeps-when-plugins-read-and-changed.md)).
