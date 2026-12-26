# ADR-0652. The mobs of a plugin think between two ticks

## Context

The tick waits for `think` of the plugin that runs the mobs of a world ([ADR-0593](ADR-0593-a-plugin-runs-the-mobs-of-a-world.md)), so thousands of minds lengthen every tick.

## Decision

- At the end of a tick the kernel posts what the mobs of each world sense. The step of the next tick that moves mobs uses the answers that are there.
- A world has one question open at a time. While it is open nothing new is asked, and an answer that comes late is used in the next tick that moves mobs.
- A mob without an answer keeps the drive and the look of its last one. What an answer does once, such as a jump, a teleport, breeding or an egg, happens once.
- An answer for a mob that is gone, that a player now rides or steers, or that is in another world is left out.
- When a call traps, the mobs of the batch are asked again in halves on the thread of the plugin, beside the tick too.

## Consequences

- A mob acts on the world as the last tick left it, without what moved earlier in the same tick.
- A slow plugin has mobs that react late, and never a late tick.
- Vanilla's own mobs still think in the tick, on its workers.
