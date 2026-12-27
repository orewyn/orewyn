# ADR-0694. One kernel service tells plugins the vibrations of a world

## Context

Vanilla's sculk sensors, shriekers, wardens and allays listen for the same vibrations, and they are plugins ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)). Only the kernel sees every step, landing, shot and block as it happens.

## Decision

`host:vibrations/listen` lets a plugin put listeners in blocks and in its own mobs, with a range. The kernel names no block that listens. It applies vanilla's rules for what a listener hears: the frequency of each event, one tick of travel for each block, sneaking, the block tags `dampens_vibrations` and `occludes_vibration_signals`, and one vibration on its way to a listener at a time, the nearest of a tick first. It shows the particle and sends each plugin one message a tick.

## Consequences

- Listeners in blocks are filed by chunk column, so one that is not near costs nothing, and a world with no listener costs one lookup. Up to 64 listening mobs of a world are looked up one by one; above that they are found through the grid that tracking keeps.
- At most 64 particles of a world are shown in a tick.
- What a listener does with what it hears, such as a sensor's cooldown and signal, is the plugin's.
- Heard are the steps and landings of players and of mobs that physics moves, the blocks that players place and break, the containers with a lid that they open, the projectiles that they throw and every projectile that lands. Other events of vanilla, such as eating or an explosion, are added as `Vibration` kinds when a plugin needs them.
- Above 64 listening mobs, one is found only in a world that has had a player, where tracking keeps its grid.
- Listeners are not saved. A plugin sets them again after a restart.
