# i1525. orewyn is only the core

Status: accepted. It supersedes [ADR 0670](0670-the-vanilla-mobs-are-a-native-module.md) once the mobs have left, and with it the choice to keep vanilla content in this repository.

## Context

The design says that the core holds no game behaviour and that plugins supply it. The code went the other way: `orewyn::vanilla` has about 89,000 lines, and parts of the kernel exist only for survival. An instance for minigames carries all of it, and a plugin that wants one vanilla feature cannot take it alone.

The owner decided on 2026-12-25 that orewyn is only the core, that whatever a minigame does not need leaves for optional plugins, and that each of these is also a library for other plugins.

## Decision

- [What the core is](../design/core.md) draws the line and is the place to look for any behaviour. The test is whether a minigame would miss it.
- Vanilla survival leaves this repository. It is built with the public SDK and has no private access.
- Engines that many plugins need stay, without content: loot, recipes, advancements, the spawn cycle, paths, sensors.
- The body of a mob is the core's and its mind is the plugin's. Health, gear, drops, leads and saving are the same for every mob and need the kernel's stages; what a mob wants is what makes it one kind.
- Hunger, the day cycle and the vanilla commands leave too, and physics stays: the owner's choice. The commands that operate the instance stay, because an instance without plugins must still be run.
- Code is removed only after a plugin passes the same recordings of vanilla. A switch for each part comes first.

## Alternatives

- **Keep the vanilla content as native modules and only add switches.** Cheapest and fastest at run time. No plugin could use a part of it, and the SDK would never have to be good enough to build it.
- **A native library that is linked into a build of the instance.** Keeps the speed. An admin could not add it as a plugin, and it would tie its releases to internal traits.
- **Move combat and fluids too.** Most minigames would then need a survival plugin.

## Consequences

- The SDK has to grow before most parts can move, which helps every plugin author.
- A part may run slower as WebAssembly than natively. Generation has not been measured; that comes before any of it moves.
- An existing survival instance has to install a plugin when it upgrades past a removal, so each removal is a breaking change.
- Chunk generation, mobs, redstone and commands each need contracts that [ADR i1175](i1175-only-generation-is-a-plugin-engine-contract.md) left out of the stable release, so the freeze ([#298](https://github.com/orewyn/orewyn/issues/298)) has to wait for them.
