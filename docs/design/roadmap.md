# Roadmap

Each minor version is one capability area. Each patch adds one part. v1 (1.0.0) supports the latest Java version only. This roadmap does not plan work after v1.

## 0.0.x Core and plugin host

- 0.0.1: The latest Java version connects, shows the MOTD, and encodes and decodes all packets. Codecs come from the versioned packet schema.
- 0.0.2: Plugin support at instance scope, with the data-access design. First event: the status ping, which lets plugins set the MOTD, player counts, player sample and version text ([requirements](../milestones/0.0.2.md)).
- 0.0.3: Plugin support at world scope ([prompt](../milestones/0.0.3.md)).
- 0.0.4: Event pipeline: decide, resolve, apply, react. Merge rules. Conflict reports at load.
- 0.0.5: Custom benchmark tool: simulated players built on the platform's own protocol codecs (client direction), scripted behaviour patterns, swarms of many players. Growth-curve regression gate (run by hand since [ADR 0505](../adr/0505-performance-does-not-block-merges.md)). Deterministic replay ([prompt](../milestones/0.0.5.md)).
- 0.0.6: Region scope and parallel ticks ([prompt](../milestones/0.0.6.md)). Done.
- 0.0.7: Hot reload: save and restore hooks, schema versions, precompiled plugin cache ([prompt](../milestones/0.0.7.md)). Done.
- 0.0.8: Rust SDK preview: templates, documentation, scope test harness ([prompt](../milestones/0.0.8.md)). Done.
- 0.0.9: Agent skills for building plugins, kept current by a drift check. A plugin can be a foundation and an extension at once ([prompt](../milestones/0.0.9.md)). Done.
- 0.0.10: Player control for plugins: kick, setback teleport, game mode and abilities, client information, keep-alive latency, per-plugin settings. Raised on the critical path for the anti-cheat plugin; runs beside 0.1.0 ([prompt](../milestones/0.0.10.md)). Done.
- 0.0.11: Display for plugins: styled system messages, action bar, titles, boss bars, sidebar objectives and teams, particles. Raised on the critical path for the SDK helper library `satchel`; runs beside 0.1.0 after 0.0.10 ([prompt](../milestones/0.0.11.md)). Done.
- 0.0.12: Client events for plugins: movement and ping, swing, dig, place, held slot, custom payloads, menus, operator levels. Raised on the critical path for the anti-cheat plugin; runs beside 0.1.x ([prompt](../milestones/0.0.12.md)).

## 0.1.x Worlds

- 0.1.0: Foundation for vanilla overworld generation and loading, with initial lighting. Built as five parallel tracks: loading and client, terrain, Anvil, lighting, features ([prompt](../milestones/0.1.0.md)).
- 0.1.1: Nether, without portals ([prompt](../milestones/0.1.1.md)).
- 0.1.2: The End, without the dragon fight ([prompt](../milestones/0.1.2.md)). Done.
- 0.1.3: Temporary worlds and templates (Anvil), with copy-on-write chunks ([prompt](../milestones/0.1.3.md)). Done.
- 0.1.4: World upgrade foundation for older Anvil data, from 1.18 on ([prompt](../milestones/0.1.4.md)). Done.
- 0.1.5: Structures: villages, strongholds, fortresses, end cities, then every other vanilla structure ([prompt](../milestones/0.1.5.md)). In progress: structure starts in all three dimensions, references and terrain adaptation, and the blocks of jigsaw structures, strongholds, mineshafts, Nether fortresses and nether fossils.

### Known gaps of 0.1

0.1 closed on 2026-12-23 with these open. The owner deferred structure mobs and performance past 0.1.

| Gap | Where it goes |
|---|---|
| The pieces of structures spawn no mobs from code (guardians, shulkers, illagers, witches, cats). The mobs of templates appear ([ADR i1499](../adr/i1499-template-mobs-are-entities-of-the-new-chunk.md)). | With the entity framework and mobs, [0.3.x](#03x-entities-and-mobs). |
| Terrain generation allocates about 2.8 MB a chunk against vanilla's 1.3 MB, so memory misses the target of twice vanilla's efficiency. Time meets it. | A later performance pass, at the latest [0.5.3](../milestones/0.5.3.md). |
| Light is about 1.4 times as fast as vanilla's engine, not 2 times, and features have not been compared with vanilla's cost ([measurements](performance.md)). | The same performance pass. |
| The full structures comparison of the overworld differs in 6 crop blocks and 1 sculk vein. | Open. |
| Ruined portals cannot be lit. | [0.2.3](../milestones/0.2.3.md). |
| No real vanilla client has checked world generation. | [Client check](../guides/client-check.md). |

The 0.1.x milestones overlap. Each prompt has a "Can start" section; in short:

| Work | Can start after |
|---|---|
| 0.1.0 track 0 (chunk model, contracts, config), track B (terrain maths), track C (Anvil, reference recorder) | Now, beside 0.0.9 |
| 0.1.0 track A (loading, client), track D (lighting) | 0.1.0 track 0 |
| 0.1.0 track E (features) | 0.1.0 track B passes terrain parity |
| 0.1.1 Nether | 0.1.0 tracks B and D; its features need track E's pipeline |
| 0.1.2 End | 0.1.1 dimension types and track E's pipeline |
| 0.1.3 Templates | 0.1.0 tracks A and C |
| 0.1.4 Upgrades | 0.1.0 tracks 0 and C |
| 0.1.5 Structures | 0.1.0 track E; Nether and End structures after 0.1.1 and 0.1.2 |

## Planned prompts

Every version up to 1.0.0 has a prompt. Those from 0.1.1 on were written before the milestones under them were built. Before you start one:

1. Read what the earlier milestones built, their reports and ADRs, and the vanilla classes of the current Java version.
2. Correct the prompt where they differ, in the first push of the milestone.
3. Take its "Can start" section as the order. Version numbers name areas, and many milestones can run in parallel.
4. Follow its "Shared and reused code" section ([principles](principles.md#reuse-and-repeatability)).
5. Apply the [security standards](security.md): the row of the milestone in "What later milestones must keep", and the six questions for every new packet handler, host import, file reader, listener, queue and config key. Limits, tests and fuzz targets arrive with the feature, not in 0.7.1.

Each prompt ends with the choices that the planner made. The owner can change any of them.

## 0.2.x Blocks and players

- 0.2.0: Player movement, collision, movement validation. The movement event, ping and pong, and custom payloads moved to [0.0.12](../milestones/0.0.12.md) ([prompt](../milestones/0.2.0.md)). In progress: players see each other, game modes, player data, collision, validation and payloads are in, and so are recorded vanilla traces, which the anti-cheat's [movement prediction](https://github.com/orewyn/assay/blob/main/docs/design/anticheat.md#how-the-prediction-works) replays, fluids, climbing, block effects, elytra and creative flight in `vanilla:physics` and the `player-walk` benchmark. A session with a vanilla client is not.
- 0.2.1: Block breaking and placing. Block-behaviour contract. Swing, dig, place and held slot events moved to [0.0.12](../milestones/0.0.12.md). Setting blocks in bounded batches, for `satchel` ([0.0.11](../milestones/0.0.11.md)) ([prompt](../milestones/0.2.1.md)). In progress: breaking, placing, the behaviour contract, light updates and bounded batches are in; the [prompt](../milestones/0.2.1.md) lists what is open.
- 0.2.2: Inventories, items, crafting, containers. Menus for `satchel` moved to [0.0.12](../milestones/0.0.12.md) ([prompt](../milestones/0.2.2.md)). In progress: the inventory, containers, crafting and its stations, furnaces, campfires, tools and cancellable container events are in; the [prompt](../milestones/0.2.2.md) lists what is open.
- 0.2.3: Fluids, gravity blocks, fire, random ticks (the scheduled tick queue, the random tick dispatcher, growth and decay and gravity blocks are built). Nether and End portals (built, [ADR 0622](../adr/0622-portals-travel-in-the-kernel.md)) ([prompt](../milestones/0.2.3.md)).
- 0.2.4: Chat, commands, vanilla operator levels (ops.json, levels 0 to 4). The operator query for staff alerts moved to [0.0.12](../milestones/0.0.12.md). The running day cycle, moved from 0.5.2 because mob spawning needs it ([prompt](../milestones/0.2.4.md)). Partly built: chat, the commands and the day cycle; the [prompt](../milestones/0.2.4.md) lists what is open.

Result: a playable creative server, ready for minigames.

## 0.3.x Entities and mobs

- 0.3.0: Entity framework: tracking, spatial grid, item entities, experience. Display entities, for holograms in `satchel` ([prompt](../milestones/0.3.0.md)).
- 0.3.1: Combat: damage stages, health, hunger, death, respawn. Attack and interact entity events ([prompt](../milestones/0.3.1.md)).
- 0.3.2: AI foundation: native pathfinding, goals and brains, spawning, mob caps ([prompt](../milestones/0.3.2.md)).
- 0.3.3: Passive overworld mobs, one plugin each ([prompt](../milestones/0.3.3.md)).
- 0.3.4: Hostile overworld mobs ([prompt](../milestones/0.3.4.md)).
- 0.3.5: Nether mobs ([prompt](../milestones/0.3.5.md)).
- 0.3.6: End mobs and the dragon fight ([prompt](../milestones/0.3.6.md)).
- 0.3.7: Villagers, trading, raids ([prompt](../milestones/0.3.7.md)).

## 0.4.x Redstone

- 0.4.0: Redstone in parity mode: vanilla update order, one region ([prompt](../milestones/0.4.0.md)).
- 0.4.1: Pistons, observers, hoppers, droppers, rails, minecarts ([prompt](../milestones/0.4.1.md)).
- 0.4.2: The technical behaviour test suite passes ([prompt](../milestones/0.4.2.md)).
- 0.4.3: Performance-mode redstone as an alternative foundation (parity Tier 2, the admin must enable it) ([prompt](../milestones/0.4.3.md)).

## 0.5.x Survival complete

- 0.5.0: Loot tables, enchanting, anvils, smithing, brewing ([prompt](../milestones/0.5.0.md)).
- 0.5.1: Advancements, statistics, recipe book ([prompt](../milestones/0.5.1.md)).
- 0.5.2: Weather, sleep, other mechanics ([prompt](../milestones/0.5.2.md)).
- 0.5.3: Performance pass: stressor curves for the integrated foundations and the example clusters ([prompt](../milestones/0.5.3.md)).

## 0.6.x Proxy and multiple instances

- 0.6.0: Proxy instance mode. Internal protocol with mTLS and signed identity ([prompt](../milestones/0.6.0.md)).
- 0.6.1: External instances (Paper, vanilla). Velocity-compatible forwarding ([prompt](../milestones/0.6.1.md)).
- 0.6.2: Cluster services: player data, chat across the cluster ([prompt](../milestones/0.6.2.md)).
- 0.6.3: Failure handling: move players from a failed instance. Highly available proxies ([prompt](../milestones/0.6.3.md)).

## 0.7.x Hardening

- 0.7.0: Operations: console, RCON, metrics, plugin profiler, backups, crash reports ([prompt](../milestones/0.7.0.md)).
- 0.7.1: Security review ([prompt](../milestones/0.7.1.md)).
- 0.7.2: Java SDK, if the Java to WebAssembly component toolchain is ready ([prompt](../milestones/0.7.2.md)).
- 0.7.3: API freeze, documentation, migration guides, release candidates ([prompt](../milestones/0.7.3.md)).

## 0.8.x World formats

- 0.8.0: Polar ([prompt](../milestones/0.8.0.md)). The storage, the converter and templates from Polar are in. Older Polar versions with upgrades, and interoperation with the reference implementation, are not proven yet.
- 0.8.1: Slime ([prompt](../milestones/0.8.1.md)). Built; checked in both directions against the current tool ([ADR i0305](../adr/i0305-the-slime-format-checked-against-the-tool.md)). Maps of older Minecraft versions load ([ADR i0306](../adr/i0306-slime-maps-of-older-minecraft.md)). Not read: Slime versions 9 to 11 ([issue 1396](https://github.com/orewyn/orewyn/issues/1396)).
- 0.8.2: Linear ([prompt](../milestones/0.8.2.md)). Built: `linear:storage` and the converter. The full check on main decides when it is done.

Formats in 0.8.x implement the internal trait `WorldStorage`. 0.7.3 does not freeze it ([ADR i1169](../adr/i1169-storage-is-not-a-plugin-contract.md)).

## 1.0.0

[Prompt](../milestones/1.0.0.md). Latest Java version only. WIT contracts frozen. Stressor curves published. Parity tiers published.
