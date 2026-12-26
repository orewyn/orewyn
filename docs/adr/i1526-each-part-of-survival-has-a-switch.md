# i1526. Each part of survival has a switch

Status: accepted

## Context

orewyn is only the core ([ADR i1525](i1525-orewyn-is-only-the-core.md)), but most of vanilla survival is still in it. An admin who runs a minigame needs to turn it off before the code leaves, and the code needs seams along which it leaves. Only world generation, mobs and redstone had IDs in `[plugins]`.

## Decision

- Each group of parts of [core](../design/core.md) has an ID, `vanilla:<part>`, set with `[plugins] "vanilla:<part>" = false`. All are on by default.
- One place, `crate::plugin::Parts`, knows the IDs. The instance builds what it builds without the part, and hands the kernel a `Parts` value.
- A part that is off does what the engine does without a plugin: nothing. The values stay: time, weather, game rules, food, statistics and recipes can still be set.
- `vanilla:mobs` off now also stops natural spawning, spawners and phantoms, not only what mobs do. The spawn rules of plugins stay.
- Peaceful recovery goes with hunger, as it restores food, and beds go with daylight, as sleeping does.
- The switches are read at start. A reload of the config does not change them.
- A test joins, moves, builds, fights, dies, respawns and uses a chest and a plugin menu with every part off. It runs in the full check, so core code that starts to need survival content fails it.

## Consequences

- A minigame instance turns survival off without a plugin.
- A part has few places where it is asked, which are where it leaves the repository.
- A plugin that takes a part over cannot use the part's ID as its own while the ID also turns the native part off. Each part that leaves must settle this.
