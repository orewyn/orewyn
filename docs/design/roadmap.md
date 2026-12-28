# Roadmap

Milestones are grouped by capability area. Each milestone adds one part. The stable release supports the latest Java version only. This roadmap does not plan work after it.

Since 2026-12-25 orewyn is [only the core](core.md). What is open in the areas below and belongs to plugins there is no longer added in this repository.

## Core and plugin host

- Protocol and status: The latest Java version connects, shows the MOTD, and encodes and decodes all packets. Codecs come from the versioned packet schema.
- Instance plugins: Plugin support at instance scope, with the data-access design. First event: the status ping, which lets plugins set the MOTD, player counts, player sample and version text ([requirements](../milestones/instance-plugins.md)).
- World plugins: Plugin support at world scope ([prompt](../milestones/world-plugins.md)).
- Event pipeline: decide, resolve, apply, react. Merge rules. Conflict reports at load.
- Benchmark tool: Custom benchmark tool: simulated players built on the platform's own protocol codecs (client direction), scripted behaviour patterns, swarms of many players. Growth-curve regression gate. Deterministic replay ([prompt](../milestones/benchmark-tool.md)). The benchmark tool and its gate have since moved to [gauge](https://github.com/orewyn/gauge) ([ADR-2692](../adr/ADR-2692-the-server-benchmarks-live-in-gauge.md)); replay and the swarm of the tests stay.
- Parallel regions: Region scope and parallel ticks ([prompt](../milestones/parallel-regions.md)). Done.
- Hot reload: save and restore hooks, schema versions, precompiled plugin cache ([prompt](../milestones/hot-reload.md)). Done.
- Rust SDK preview: templates, documentation, scope test harness ([prompt](../milestones/rust-sdk.md)). Done.
- Agent skills for building plugins, kept current by a drift check. One plugin can provide several engine contracts and add game logic ([prompt](../milestones/agent-skills.md)). Done. The skills have since left this repository ([ADR-2674](../adr/ADR-2674-no-agent-skills-git-hooks-or-claude-scripts.md)).
- Player control for plugins: kick, setback teleport, game mode and abilities, client information, keep-alive latency, per-plugin settings. Raised on the critical path; runs beside the overworld milestone ([prompt](../milestones/player-control.md)). Done.
- Plugin display: Display for plugins: styled system messages, action bar, titles, boss bars, sidebar objectives and teams, particles. Raised on the critical path for the SDK helper library `cooper`; runs beside the overworld milestone, after player control ([prompt](../milestones/plugin-display.md)). Done.
- Client events for plugins: movement and ping, swing, dig, place, held slot, custom payloads, menus, operator levels. Raised on the critical path; runs beside the worlds milestones ([prompt](../milestones/client-events.md)).

## Worlds

- Overworld: Basis for vanilla overworld generation and loading, with initial lighting. Built as five parallel tracks: loading and client, terrain, Anvil, lighting, features ([prompt](../milestones/overworld.md)).
- Nether, without portals ([prompt](../milestones/nether.md)).
- The End, without the dragon fight ([prompt](../milestones/the-end.md)). Done.
- Temporary worlds and templates (Anvil), with copy-on-write chunks ([prompt](../milestones/temporary-worlds.md)). Done.
- World upgrades: World upgrades for older Anvil data, from 1.18 on ([prompt](../milestones/world-upgrades.md)). Done.
- Structures: villages, strongholds, fortresses, end cities, then every other vanilla structure ([prompt](../milestones/structures.md)). Generation moved to `fallow:world-gen` ([ADR-0564](../adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)), whose tests compare it with vanilla. The core keeps jigsaw assembly and templates.

### Known gaps of the worlds milestones

The worlds milestones closed on 2026-12-23 with these open. The owner deferred structure mobs and performance past them.

| Gap | Where it goes |
|---|---|
| The pieces of structures spawn no mobs from code (guardians, shulkers, illagers, witches, cats). The mobs of templates appear ([ADR-0548](../adr/ADR-0548-template-mobs-are-entities-of-the-new-chunk.md)). | With the entity framework and mobs, [entities and mobs](#entities-and-mobs). |
| The memory and the feature cost of terrain generation were measured on the generator that left the core. | `fallow:world-gen` ([ADR-0564](../adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)). |
| Light is about 1.4 times as fast as vanilla's engine, not 2 times ([measurements](performance.md)). | A later performance pass, at the latest [performance pass](../milestones/performance-pass.md). |
| Overworld structures differ from vanilla in 6 crop blocks and 1 sculk vein. | [orewyn/fallow#348](https://github.com/orewyn/fallow/issues/348). |
| Ruined portals cannot be lit. | [fluids and portals](../milestones/fluids-and-portals.md). |

The worlds milestones overlap. Each prompt has a "Can start" section; in short:

| Work | Can start after |
|---|---|
| Overworld: track 0 (chunk model, contracts, config), track B (terrain maths), track C (Anvil, reference recorder) | Now, beside agent skills |
| Overworld: track A (loading, client), track D (lighting) | Overworld track 0 |
| Overworld: track E (features) | Overworld track B passes terrain parity |
| Nether | Overworld tracks B and D; its features need track E's pipeline |
| The End | Nether dimension types and the pipeline of overworld track E |
| Temporary worlds | Overworld tracks A and C |
| World upgrades | Overworld tracks 0 and C |
| Structures | Overworld track E; Nether and End structures after the nether and the End |

## Planned prompts

Every milestone up to the stable release has a prompt. Those from the nether milestone on were written before the milestones under them were built. Before you start one:

1. Read what the earlier milestones built, their reports and ADRs, and how vanilla of the current Java version behaves.
2. Correct the prompt where they differ, in the first push of the milestone.
3. Take its "Can start" section as the order. The groups name areas, and many milestones can run in parallel.
4. Follow its "Shared and reused code" section ([principles](principles.md#reuse-and-repeatability)).
5. Apply the [security standards](security.md): the row of the milestone in "What later milestones must keep", and the six questions for every new packet handler, host import, file reader, listener, queue and config key. Limits, tests and fuzz targets arrive with the feature, not in the security review.

Each prompt ends with the choices that the planner made. The owner can change any of them.

## Blocks and players

- Movement: Player movement, collision, movement validation. The movement event, ping and pong, and custom payloads moved to [client events](../milestones/client-events.md) ([prompt](../milestones/movement.md)). In progress: players see each other, game modes, player data, collision, validation and payloads are in, and so are recorded vanilla traces, fluids, climbing, block effects, elytra and creative flight in `vanilla:physics` and a `player-walk` benchmark. A session with a vanilla client is not.
- Breaking and placing: Block breaking and placing. Block-behaviour contract. Swing, dig, place and held slot events moved to [client events](../milestones/client-events.md). Setting blocks in bounded batches, for `cooper` ([plugin display](../milestones/plugin-display.md)) ([prompt](../milestones/breaking-and-placing.md)). In progress: breaking, placing, the behaviour contract, light updates and bounded batches are in; the [prompt](../milestones/breaking-and-placing.md) lists what is open.
- Inventories, items, crafting, containers. Menus for `cooper` moved to [client events](../milestones/client-events.md) ([prompt](../milestones/inventories.md)). In progress: the inventory, containers, crafting and its stations, furnaces, campfires, tools and cancellable container events are in; the [prompt](../milestones/inventories.md) lists what is open.
- Fluids and portals: Fluids, gravity blocks, fire, random ticks (the scheduled tick queue, the random tick dispatcher, growth and decay and gravity blocks are built). Nether and End portals (built, [ADR-0228](../adr/ADR-0228-portals-travel-in-the-kernel.md)) ([prompt](../milestones/fluids-and-portals.md)).
- Chat and commands: Chat, commands, vanilla operator levels (ops.json, levels 0 to 4). The operator query for staff alerts moved to [client events](../milestones/client-events.md). The running day cycle, moved from weather and sleep because mob spawning needs it ([prompt](../milestones/chat-and-commands.md)). Partly built: chat, the commands and the day cycle; the [prompt](../milestones/chat-and-commands.md) lists what is open.

Result: a playable creative server, ready for minigames.

## Entities and mobs

- Entities: Entity framework: tracking, spatial grid, item entities, experience. Display entities, for holograms in `cooper` ([prompt](../milestones/entities.md)).
- Combat: damage stages, health, hunger, death, respawn. Attack and interact entity events ([prompt](../milestones/combat.md)).
- Mob AI: AI basics: native pathfinding, goals and brains, spawning, mob caps ([prompt](../milestones/mob-ai.md)).
- Passive mobs: Passive overworld mobs, one plugin each ([prompt](../milestones/passive-mobs.md)).
- Hostile mobs: Hostile overworld mobs ([prompt](../milestones/hostile-mobs.md)).
- Nether mobs ([prompt](../milestones/nether-mobs.md)).
- End mobs and the dragon fight ([prompt](../milestones/end-mobs.md)).
- Villagers and raids: Villagers, trading, raids ([prompt](../milestones/villagers-and-raids.md)).

## Redstone

- Redstone in parity mode: vanilla update order, one region ([prompt](../milestones/redstone.md)).
- Pistons and minecarts: Pistons, observers, hoppers, droppers, rails, minecarts ([prompt](../milestones/pistons-and-minecarts.md)).
- Redstone test suite: The technical behaviour test suite passes ([prompt](../milestones/redstone-test-suite.md)).
- Fast redstone: Performance-mode redstone as an alternative plugin (parity Tier 2, the admin must enable it) ([prompt](../milestones/fast-redstone.md)).

## Full survival

- Loot and stations: Loot tables, enchanting, anvils, smithing, brewing ([prompt](../milestones/loot-and-stations.md)).
- Advancements, statistics, recipe book ([prompt](../milestones/advancements.md)).
- Weather and sleep: Weather, sleep, other mechanics ([prompt](../milestones/weather-and-sleep.md)).
- Performance pass: stressor curves for the integrated plugins and the example clusters ([prompt](../milestones/performance-pass.md)).

## Proxy and clusters

- Proxy instance mode. Internal protocol with mTLS and signed identity ([prompt](../milestones/proxy.md)).
- External instances (Paper, vanilla). Velocity-compatible forwarding ([prompt](../milestones/external-instances.md)).
- Cluster services: player data, chat across the cluster ([prompt](../milestones/cluster-services.md)).
- Failover: Failure handling: move players from a failed instance. Highly available proxies ([prompt](../milestones/failover.md)).

## Hardening

- Operations: console, RCON, metrics, plugin profiler, backups, crash reports ([prompt](../milestones/operations.md)).
- Security review ([prompt](../milestones/security-review.md)). Done.
- Java SDK, if the Java to WebAssembly component toolchain is ready ([prompt](../milestones/java-sdk.md)).
- API freeze, documentation, migration guides, release candidates ([prompt](../milestones/api-freeze.md)).

## World formats

- Polar ([prompt](../milestones/polar.md)). The storage, the converter and templates from Polar are in. Older Polar versions with upgrades, and interoperation with the reference implementation, are not proven yet.
- Slime ([prompt](../milestones/slime.md)). Built; checked in both directions against the current tool ([ADR-0309](../adr/ADR-0309-the-slime-format-checked-against-the-tool.md)). Maps of older Minecraft versions, in Slime versions 9 to 13, load ([ADR-0682](../adr/ADR-0682-slime-versions-9-to-11.md)).
- Linear ([prompt](../milestones/linear.md)). Built: `linear:storage` and the converter. The full check on main decides when it is done.

These formats implement the internal trait `WorldStorage`. The API freeze does not freeze it ([ADR-0476](../adr/ADR-0476-storage-is-not-a-plugin-contract.md)).

## The stable release

[Prompt](../milestones/stable-release.md). Latest Java version only. WIT contracts frozen. Stressor curves published. Parity tiers published.
