# i0198. Hunger is a kernel step, and difficulty is a world's

Status: accepted

## Context

[Issue 198](https://github.com/orewyn/orewyn/issues/198) asks for hunger, food, natural healing and a world difficulty, with vanilla's numbers. The rules were already pure functions of [ADR 0220](0220-pure-combat-rules.md) with no caller. Combat is a kernel step ([ADR i0196](i0196-melee-damage-is-a-kernel-pipeline-with-stage-events.md)).

## Decision

- `orewyn::kernel::hunger` keeps the food data beside the health of each player, and ticks it after the environment. Movement, jumps, attacks, hurts and broken blocks add exhaustion where the kernel already sees them. Creative and spectator players gain none.
- A food is a use of the held item: it counts its ticks while the same item stays in the same slot, then feeds and leaves its bowl, bottle or bucket. The table of foods is the one of the combat rules; a `food` component on a stack is not read.
- Starvation goes through `strike` as `minecraft:starve`, so plugins see it in `orewyn:player/damage`.
- The difficulty of a world is `difficulty` in the config, else `difficulty_settings.difficulty` of the save's `level.dat`, else vanilla's `easy`. Worlds of one save share it, and `/difficulty` writes it to the save. Before this, every world acted as `normal`.
- Food data is saved with the player under vanilla's keys.
- `cargo xtask food-record` records vanilla traces on each difficulty, which the pure rules replay.

## Consequences

- There is no event for eating, healing or a change of food. Protection against starvation is by cancelling the damage.
- Food gives and removes its effects through `Food::consume` ([ADR i0199](i0199-status-effects-are-synced-by-difference.md)).
- Potions are drunk by the same step since [#790](https://github.com/orewyn/orewyn/issues/790): a potion is a drink without food points, whose effects come from the stack. Not built: the effects of a suspicious stew and the teleport of a chorus fruit; others see no eating animation; no burp. Health is still not saved ([#578](https://github.com/orewyn/orewyn/issues/578)).
- The six questions of the [security standards](../design/security.md): no new packet read, host import, listener or queue. The one new config key, `difficulty`, takes four words and refuses any other. The food keys of player data are clamped to vanilla's ranges. `/difficulty` needs operator level 2.
