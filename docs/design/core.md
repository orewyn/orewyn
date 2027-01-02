# What the core is

Orewyn is only the core: what every game needs, whatever it is. It is complete without any plugin, and it knows no plugin by name. Everything that only vanilla survival needs belongs in plugins outside this repository, built with the public SDK ([ADR-0554](../adr/ADR-0554-orewyn-is-only-the-core.md)). [Fallow](https://github.com/orewyn/fallow) owns vanilla behaviour, and Orewyn owns what enables it ([ADR-3375](../adr/ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)).

## Where a behaviour belongs

Ask in this order. The first yes decides.

1. **Is it vanilla survival or gameplay behaviour?** A plugin's: [Fallow](https://github.com/orewyn/fallow) brings it. The core gives what a plugin lacks for it, and no more. Movement, physics and combat are the exceptions, and they are core.
2. **Does it go wrong when the instance disagrees with the client?** Core. That is moving, placing a block, swinging a boat and moving an item in a screen, and what the protocol needs.
3. **Would a minigame with no survival in it miss it?** Core. Think of an arena, a race, a build contest and a bed war.
4. **Is it an engine that several plugins need, and that only the instance can run well?** The engine is core, with no content in it. The rules and data that make it vanilla are a plugin's.
5. Otherwise it is a plugin's.

None of these is a reason to build behaviour here ([ADR-3375](../adr/ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)):

- The client knows the item or shows the act by itself.
- The item data holds the rule.
- Native code for it, or for a part of it, is in this repository.
- A row of the [vanilla audit](../reference/vanilla-audit.md) names Orewyn. The line decides, and the row follows it.

An engine without a plugin does nothing: the spawn cycle spawns no mob, the crafting grid matches no recipe, the food bar stays full and the sun stands still.

## The line

| Area | Core | Plugins |
|---|---|---|
| Clients | Protocol, login, proxy, cluster | |
| Worlds | Storage formats, upgrades, light, templates, a flat world, the contract for generators | The vanilla generators, their structures and features |
| Movement | Physics, collision, move checks, riding, boats, elytra | Rails and minecarts |
| Blocks | Placing, breaking, support and shape, doors and gates by hand, signs, chests, flowing water and lava, falling blocks, TNT and explosions, the queue of block ticks | What tools and hands do to blocks, such as stripping, tilling, paths, carving, composters and cauldrons; the debug stick and the click on a light block; what a projectile does to the block that it hits; the powder snow that melts under what burns ([ADR-3681](../adr/ADR-3681-plugins-melt-powder-snow.md)); growth, decay, fire spread, oxidation, dripstone; circuits, pistons, hoppers, dispensers |
| Items | Inventories, containers, screens, menus, dropped items and the owner that alone may pick one up ([ADR-3651](../adr/ADR-3651-the-owner-of-an-item-limits-who-picks-it-up.md)), item components, the recipe matcher | Which dropped items get an owner; the vanilla recipes; the work of furnaces, brewing stands, enchanting tables, smithing tables, anvils, grindstones, looms, cartography tables and beacons; the new map of a used empty map |
| Players | Health, using an item for its time (also an item that a plugin claims), potions and the effects themselves, experience, death, respawn, game modes | Hunger, what food and drink give and do, such as the teleport of a chorus fruit, healing by food, starving; the totem of undying, for mobs too; beds and anchors as respawn points |
| Combat | Damage stages, armour, enchantments in a fight, also the added enchantments and damage types as far as a fight runs vanilla's, shields, melee with swords, maces and spears, projectiles and how they bounce | Which projectiles a mob turns away, and when ([ADR-3182](../adr/ADR-3182-the-mind-of-a-mob-says-which-projectiles-it-turns-away.md)) |
| Entities | Tracking, saving, the body of a mob: health, gear, effects, drops, riders, and the leash: who holds it, its pull, saving and showing it; the contract for mobs, the claim `build` that makes mobs of blocks | The mind of a mob, what shears, buckets, bowls and brushes take from it, passing a lead on, breeding, taming, trading, hives, the patterns of golems |
| Services for mobs | Paths, sensors, movement, the spawn cycle with its caps and despawning | Which mob spawns where |
| Data packs | Finding and ordering the packs of a world, their tags, recipes, loot tables, predicates, item modifiers, advancements and structures, and reading any of their files for a plugin (tags, recipes and structures are read, the rest is decided and not built: [ADR-0708](../adr/ADR-0708-data-packs-give-what-vanilla-reloads.md)) | World generation, dialogs and functions from packs |
| Registries of the client | Reading, checking and sending the entries that plugins and data packs add, such as enchantments, damage types and biomes ([ADR-2615](../adr/ADR-2615-plugins-add-registry-entries-as-data.md)) | The entries; what an added enchantment does beyond the effects that the core runs |
| Loot | The loot engine, what a broken block drops | What structure chests, fishing, vaults and brushing give |
| Progress | The engine for advancements, storing and showing statistics, the recipe book | The vanilla advancements, counting the vanilla statistics, recipe unlocks |
| Time and weather | The time and weather of a world as values that are set and shown, where rain and snow fall, game rules, the border | The day cycle, weather that changes by itself, what the weather leaves on blocks: ice, snow layers and filled cauldrons ([ADR-3980](../adr/ADR-3980-plugins-do-what-the-weather-leaves-on-blocks.md)); sleeping through the night |
| Travel | Moving a player between worlds, the portal event | Building, lighting and linking portals |
| Commands | The registry, permissions, argument types and selectors, the console and RCON; `version`, which a plugin may replace, and on the proxy `instance` and `proxy-version`; an admin can turn off any command ([ADR-3413](../adr/ADR-3413-the-commands-that-orewyn-provides.md)) | Every other command: the vanilla ones, also those that operate the instance, such as `stop`, `op`, `ban` and `whitelist`; functions and command blocks |

## Rules

- The core never names, links to or tests against a plugin outside this repository. What it lacks for one, it gets as a general capability in the SDK.
- Vanilla parity stays the goal of what is core: physics, combat and light are still held to recordings.
- A plugin that brings vanilla behaviour gets no private access. It uses the contracts that every author has.
- The core may read content of vanilla survival from the extracted data, but only when a plugin turns it on. The crafting, stonecutting and cooking recipes work so: a plugin turns on a whole kind, and other plugins can still remove one recipe ([ADR-0709](../adr/ADR-0709-a-plugin-turns-on-the-recipes-of-the-data.md), [ADR-3474](../adr/ADR-3474-cooking-recipes-can-be-turned-on.md)).
- Survival and vanilla gameplay behaviour is a plugin's, also where the client fixes what it does. The core gives the capability, such as the screen, the slots and the hook. Looms and cartography tables are a plugin's ([ADR-0745](../adr/ADR-0745-plugins-run-looms-and-cartography-tables.md)), and so is a grindstone, through the hook `grind` ([ADR-0717](../adr/ADR-0717-plugins-run-grindstones-and-the-core-runs-looms.md)). The hooks of the loom and the cartography table are `weave` and `chart` ([ADR-0746](../adr/ADR-0746-hooks-for-looms-and-cartography-tables.md)). A station that no plugin claims works only with the recipes of data packs and plugins ([ADR-1539](../adr/ADR-1539-the-instance-holds-no-station-rules.md)).
- New survival behaviour is not added here.
- No other command is added here. What a command does is a call that a plugin can make, with a permission.

## Today

The code does not follow the line yet. Each part of the right column that is in this repository has [a switch in `[plugins]`](../guides/plugins.md#turn-off-parts-of-vanilla-survival), and a test plays with all of them off ([ADR-0555](../adr/ADR-0555-each-part-of-survival-has-a-switch.md)). Some of the column has none yet: respawn anchors, rails, breeding and taming. Minecarts have no switch either: one plugin claims their movement (`minecarts`), and the core then rides none ([ADR-4072](../adr/ADR-4072-a-plugin-moves-the-minecarts.md)). `orewyn::vanilla` holds nearly all of the right column, and `orewyn::kernel` holds parts of it (`commands`, `hives`, `minecart`, the breeding in `entities`). It leaves in this order, in the milestone [Orewyn is only the core](https://github.com/orewyn/orewyn/milestone/19):

1. Each part has a switch in `[plugins]` ([#1526](https://github.com/orewyn/orewyn/issues/1526), done). The core has its own flat world, the default of a new instance ([#1527](https://github.com/orewyn/orewyn/issues/1527), done).
2. The SDK gets what the parts need: the vanilla data ([#1528](https://github.com/orewyn/orewyn/issues/1528)), whole generators ([#1529](https://github.com/orewyn/orewyn/issues/1529)), many mobs ([#1530](https://github.com/orewyn/orewyn/issues/1530)) with bodies ([#1531](https://github.com/orewyn/orewyn/issues/1531)), block behaviour ([ADR-0561](../adr/ADR-0561-plugins-give-blocks-their-behaviour.md), [#1533](https://github.com/orewyn/orewyn/issues/1533)), stations ([ADR-0563](../adr/ADR-0563-plugins-run-station-blocks.md), [#1534](https://github.com/orewyn/orewyn/issues/1534)), beacons and conduits ([ADR-0669](../adr/ADR-0669-plugins-give-the-effects-of-beacons-and-conduits.md), [#2009](https://github.com/orewyn/orewyn/issues/2009)), commands ([#1543](https://github.com/orewyn/orewyn/issues/1543)) and hunger ([#1544](https://github.com/orewyn/orewyn/issues/1544)).
3. A part is removed here once a plugin passes the same recordings ([#1535](https://github.com/orewyn/orewyn/issues/1535) to [#1540](https://github.com/orewyn/orewyn/issues/1540), [#1542](https://github.com/orewyn/orewyn/issues/1542)). Until then the native code stays and works.
4. The commands that operate the instance leave too: plugins get their names and what they do ([#3414](https://github.com/orewyn/orewyn/issues/3414) to [#3417](https://github.com/orewyn/orewyn/issues/3417)), the proxy gets `instance` ([#3424](https://github.com/orewyn/orewyn/issues/3424)), and then they are removed from the instance ([#3420](https://github.com/orewyn/orewyn/issues/3420)).
