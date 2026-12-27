# ADR-0717. Plugins run grindstones, and the core runs looms and cartography tables

## Context

The stations leave the core for plugins ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)), and no hook covers the grindstone, the loom or the cartography table. Their rules are code in vanilla and not recipes, so [ADR-0709](ADR-0709-a-plugin-turns-on-the-recipes-of-the-data.md) does not cover them either. The client works out a loom by itself: which items fit, the list of patterns and its numbers, the limit of six layers and the result. For a cartography table it fixes which items fit and draws what paper, an empty map and a glass pane do.

## Decision

- The loom and the cartography table are the core's. They work on every instance, with no plugin and no switch. The patterns and tags of the loom come from the data that the instance sends to its clients.
- The grindstone is a plugin's. The hook `grind` joins `orewyn:block/station`, with the claims and permission of [ADR-0563](ADR-0563-plugins-run-station-blocks.md).
- `grind` gets both slots, each with its count or empty. It answers with the result and the experience, or with nothing.
- The core keeps the grindstone's screen, its sound and which items fit: those that wear and those with an enchantment, as the client has it. Taking the result uses up both slots whole and drops the experience as orbs.
- `grind` is asked and checked like the anvil of [ADR-0675](ADR-0675-plugins-run-smithing-tables-and-anvils.md): before each click and each screen, for the exact stacks. The experience is that of the answer that the click used, so a plugin may draw it at random. The result must be the same for the same stacks.
- A claimed grindstone uses no vanilla rule, also with `vanilla:crafting` on. One that nobody claims makes nothing once that part has left the core.

## Consequences

- No plugin can give a loom other patterns or more layers, or a cartography table other items: the client would show something else.
- A plugin that wants no looms or cartography tables refuses the use of the block.
- An instance with `vanilla:crafting` off has working looms and cartography tables.
