# ADR-4088. Plugins read every leash, and give one its own lengths

## Context

[ADR-3147](ADR-3147-mobs-and-boats-hold-leashes.md) lets a plugin tie a leash, but not read one, and every leash has vanilla's 12 and 6 blocks and a straight pull. What hangs from a happy ghast has longer leashes and four springs. That is vanilla behaviour, which is a plugin's (orewyn/orewyn#3374).

## Decision

- `host:entities/read.leashes` lists the leashes whose mob or boat is near a point, each with the UUID, type, feet, velocity, yaw and size of both ends. The kernel publishes it once a plugin imports it.
- `host:entities/any.set-leash-lengths` gives the leash of a mob or boat a breaking and an elastic length, which hold for one holder. The breaking length is at most 64 blocks, and also bounds what can tie it.
- An elastic length of 0 stops the kernel's pull. The plugin pulls with `push`. The kernel has no springs of its own.
- The lengths go when the leash comes off or its mob or boat is gone. They are not saved.

## Consequences

- A leash longer than 12 blocks that is saved breaks after a restart, unless the plugin gives its lengths before the kernel finds the holder.
- A plugin that pulls sees each end as the last tick left it, so its pull is a tick behind.
- A player's velocity reads as zero, because their client moves them.
