# i0200. Death and respawn are kernel steps

Status: accepted, amended by [i0904](i0904-a-player-who-leaves-dead-respawns-at-the-join.md) (who leaves while dead)

## Context

A player that would die was healed in full ([ADR i0196](i0196-melee-damage-is-a-kernel-pipeline-with-stage-events.md)). Milestone [0.3.1](../milestones/0.3.1.md) asks for vanilla's death: the message, drops, experience, the respawn screen, the spawn point and `keep_inventory`.

## Decision

- The kernel kills a player in the same step that applies the last blow (`orewyn::kernel::death`), so every damage source that goes through `strike` gets death with it.
- A death message is a translation key and names, built from the `message_id` of the damage type. The client translates it.
- A dead player stays a member of its world. It takes no damage, picks nothing up, enters no portal, and its client's actions in the world are dropped. Others see it fall for 20 ticks.
- A respawn is at the spawn point of the world, or from a Nether or an End at that of the world its portals lead back to. Moves do not count until the client confirms it, as after any teleport.
- Tracking leaves the respawned player out for one tick, so that it and the others see each other anew without a second mechanism.
- A player that leaves while dead respawns when it joins again ([ADR i0904](i0904-a-player-who-leaves-dead-respawns-at-the-join.md)).

## Consequences

- No bed or respawn anchor ([#257](https://github.com/orewyn/orewyn/issues/257)). The spread by `respawn_radius` came with [ADR i1043](i1043-a-configured-spawn-is-exact.md).
- No kill credit and no fall variants of the messages: they need the environment damage of [#197](https://github.com/orewyn/orewyn/issues/197).
- Curse of vanishing and named weapons are not read ([#578](https://github.com/orewyn/orewyn/issues/578)).
- Plugins hear nothing of a death or a respawn yet ([#203](https://github.com/orewyn/orewyn/issues/203)).
