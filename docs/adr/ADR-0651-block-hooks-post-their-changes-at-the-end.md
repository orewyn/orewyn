# ADR-0651. Block hooks run beside the tick and post their changes when they end

## Context

A chain of block updates runs in the plugin and sets blocks in the live world, where the core reacts before the set returns ([ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md)). A hook that runs beside the tick has no live world.

## Decision

This holds for every hook of `orewyn:block/behaviour` except `use-block`. It replaces what ADR-0561 says about when a chain's changes apply and how the core reacts to them.

- A hook reads the sections of the newest view as its call starts. Its own sets, and those alone, show in what it reads at once: the copy that the plugin holds takes them.
- The sets, breaks, ticks, block events and effects of a call are posted as one group when the call ends, and applied in their order with nothing in between, at the next point where the tick takes changes in. A call that traps posts nothing.
- What the core does in answer, natively, happens as each change is applied. Claimed pairs that this touches become new starts, for the plugin that set the block as for any other.
- A set or a break names the state that the plugin saw there. When the block is another one by then, that change is left out and the position is a neighbour change start for the plugin, if it claims that pair. The rest of the group applies.
- A scheduled tick counts from the tick that the starts of the call belong to, not from when the group is applied. One that is due already runs in the next tick.
- Groups that start further calls do so at most 64 deep in a tick. What is left waits for the next tick.

## Consequences

- The core reacts after a chain and not in the middle of it, so all pairs whose order matters to a circuit belong to one plugin, blocks of the core included.
- A chain can act on a block that changed since the view. The change of that block is a start of its own that is already on its way, so the plugin looks again.
- A plugin that is slow makes a circuit late by the time it takes, and its period stays as long as each answer comes within the delay.
