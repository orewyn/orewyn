# ADR-0270. Death and respawn are kernel steps

## Context

Vanilla's death has a message, drops, experience, a respawn screen, a spawn point and `keep_inventory`, and every damage source can cause it.

## Decision

- The kernel kills a player in the same step that applies the last blow (`orewyn::kernel::death`), so every damage source that goes through `strike` gets death with it.
- A death message is a translation key and names, built from the `message_id` of the damage type. The client translates it.
- A dead player stays a member of its world. It takes no damage, picks nothing up, enters no portal, and its client's actions in the world are dropped. Others see it fall for 20 ticks.
- A player without a respawn point of its own ([ADR-0289](ADR-0289-sleep-beds-and-respawn-points.md)) respawns at the spawn point of the world, or from a Nether or an End at that of the world its portals lead back to. Moves do not count until the client confirms the respawn, as after any teleport.
- Tracking leaves the respawned player out for one tick, so that it and the others see each other anew without a second mechanism.
- Plugins hear and decide death and respawn ([ADR-0436](ADR-0436-plugins-decide-death-and-respawn.md)).
