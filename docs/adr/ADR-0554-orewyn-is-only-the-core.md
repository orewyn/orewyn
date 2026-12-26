# ADR-0554. orewyn is only the core

## Context

The core holds no game behaviour, and plugins supply it. Native modules with only switches would be cheaper and faster, but no plugin could use a part of them and the SDK would never have to be good enough to build them.

## Decision

- `docs/design/core.md` draws the line between the core and plugins. The test is whether a minigame would miss it. Whatever a minigame does not need leaves for optional plugins, and each of these is also a library for other plugins.
- Vanilla survival leaves this repository. It is built with the public SDK and has no private access.
- Engines that many plugins need stay, without content: loot, recipes, advancements, the spawn cycle, paths, sensors.
- The body of a mob is the core's and its mind is the plugin's: health, gear, drops, leads and saving are the same for every mob.
- Hunger, the day cycle and the vanilla commands leave. Physics, combat and fluids stay. The commands that operate the instance stay, because an instance without plugins must still be run.
- Code is removed only after a plugin passes the same recordings of vanilla, except the vanilla terrain generators ([ADR-0564](ADR-0564-the-core-does-not-generate-vanilla-terrain.md)). Each part has a switch first ([ADR-0555](ADR-0555-each-part-of-survival-has-a-switch.md)).

## Consequences

- A part may run slower as WebAssembly than natively.
- An existing survival instance has to install a plugin when it upgrades past a removal, so each removal is a breaking change.
