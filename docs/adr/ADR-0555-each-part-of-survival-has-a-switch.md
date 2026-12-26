# ADR-0555. Each part of survival has a switch

## Context

An admin who runs a minigame has to turn survival off while its code is still in the core ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)), and the code needs seams along which it leaves.

## Decision

- Each group of survival parts has an ID, `vanilla:<part>`, set with `[plugins] "vanilla:<part>" = false`. All are on by default.
- One place, `crate::plugin::Parts`, knows the IDs. The instance builds what it builds without the part and hands the kernel a `Parts` value.
- A part that is off does nothing, as the engine does without a plugin. The values stay: time, weather, game rules, food, statistics and recipes can still be set.
- `vanilla:mobs` off also stops natural spawning, spawners and phantoms. The spawn rules of plugins stay.
- Peaceful recovery goes with hunger, as it restores food.
- The switches are read at start. A reload of the config does not change them.
- A test joins, moves, builds, fights, dies, respawns and uses a chest and a plugin menu with every part off. It runs in the full check, so that core code that starts to need survival content fails it.

## Consequences

A plugin that takes a part over cannot use the part's ID as its own while the ID also turns the native part off. Each part that leaves must settle this.
