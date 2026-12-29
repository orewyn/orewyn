# ADR-2872. A fall that hurts a mount hurts its riders

## Context

The client of the rider who steers moves a mount ([ADR-0736](ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md)), so the kernel followed no fall of it. In vanilla, how safely each kind of mob falls is one of its attributes, and a horse passes a fall on only when the fall hurts it.

## Decision

The kernel follows the falls of a mount from the moves it accepts. When a fall hurts a mob, its riders take the same fall, each by its own safe distance and multiplier. When it does not hurt the mob, the riders take none. The kernel names no kind of mount: the plugin of the mobs sets `safe_fall_distance` and `fall_damage_multiplier`, such as 6 and 0.5 for a horse of vanilla. A mount that flies has no falls.

## Consequences

A mount takes the attributes of any mob, 3 blocks and 1, until its plugin sets others. A llama of vanilla hurts nobody below 6 blocks; here it does so only if its plugin raises its safe distance, which then lowers the damage of longer falls.
