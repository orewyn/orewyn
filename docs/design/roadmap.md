# Roadmap

Each minor version is one capability area. Each patch adds one part. v1 (1.0.0) supports the latest Java version only. This roadmap does not plan work after v1.

## 0.0.x Core and plugin host

- 0.0.1: The latest Java version connects, shows the MOTD, and encodes and decodes all packets. Codecs come from the versioned packet schema.
- 0.0.2: Plugin support at instance scope, with the data-access design. First event: the status ping, which lets plugins set the MOTD, player counts, player sample and version text ([requirements](../milestones/0.0.2.md)).
- 0.0.3: Plugin support at world scope ([prompt](../milestones/0.0.3.md)).
- 0.0.4: Event pipeline: decide, resolve, apply, react. Merge rules. Conflict reports at load.
- 0.0.5: Custom benchmark tool: simulated players built on the platform's own protocol codecs (client direction), scripted behaviour patterns, swarms of many players. Growth-curve regression gate in the commit checks ([ADR 0014](../adr/0014-pre-commit-checks-instead-of-ci.md)). Deterministic replay ([prompt](../milestones/0.0.5.md)).
- 0.0.6: Region scope and parallel ticks ([prompt](../milestones/0.0.6.md)). Done.
- 0.0.7: Hot reload: save and restore hooks, schema versions, precompiled plugin cache ([prompt](../milestones/0.0.7.md)). Done.
- 0.0.8: Rust SDK preview: templates, documentation, scope test harness ([prompt](../milestones/0.0.8.md)). Done.
- 0.0.9: Agent skills for building plugins, kept current by a drift check. A plugin can be a foundation and an extension at once ([prompt](../milestones/0.0.9.md)). Done.
- 0.0.10: Player control for plugins: kick, setback teleport, game mode and abilities, client information, keep-alive latency, per-plugin settings. Raised on the critical path for the anti-cheat plugin; runs beside 0.1.0 ([prompt](../milestones/0.0.10.md)). Done.
- 0.0.11: Display for plugins: styled system messages, action bar, titles, boss bars, sidebar objectives and teams, particles. Raised on the critical path for the SDK helper library `loam-kit`; runs beside 0.1.0 after 0.0.10 ([prompt](../milestones/0.0.11.md)). Done.
- 0.0.12: Client events for plugins: movement and ping, swing, dig, place, held slot, custom payloads, menus, operator levels. Raised on the critical path for the anti-cheat plugin; runs beside 0.1.x ([prompt](../milestones/0.0.12.md)).

## 0.1.x Worlds

- 0.1.0: Foundation for vanilla overworld generation and loading, with initial lighting. Built as five parallel tracks: loading and client, terrain, Anvil, lighting, features ([prompt](../milestones/0.1.0.md)).
- 0.1.1: Nether, without portals ([prompt](../milestones/0.1.1.md)).
- 0.1.2: The End, without the dragon fight ([prompt](../milestones/0.1.2.md)).
- 0.1.3: Temporary worlds and templates (Anvil), with copy-on-write chunks ([prompt](../milestones/0.1.3.md)).
- 0.1.4: World upgrade foundation for older Anvil data, from 1.18 on ([prompt](../milestones/0.1.4.md)).
- 0.1.5: Structures: villages, strongholds, fortresses, end cities, then every other vanilla structure ([prompt](../milestones/0.1.5.md)).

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

## 0.2.x Blocks and players

- 0.2.0: Player movement, collision, movement validation. The movement event, ping and pong, and custom payloads moved to [0.0.12](../milestones/0.0.12.md).
- 0.2.1: Block breaking and placing. Block-behaviour contract. Swing, dig, place and held slot events moved to [0.0.12](../milestones/0.0.12.md). Setting blocks in bounded batches, for `loam-kit` ([0.0.11](../milestones/0.0.11.md)).
- 0.2.2: Inventories, items, crafting, containers. Menus for `loam-kit` moved to [0.0.12](../milestones/0.0.12.md).
- 0.2.3: Fluids, gravity blocks, fire, random ticks.
- 0.2.4: Chat, commands, vanilla operator levels (ops.json, levels 0 to 4). The operator query for staff alerts moved to [0.0.12](../milestones/0.0.12.md).

Result: a playable creative server, ready for minigames.

## 0.3.x Entities and mobs

- 0.3.0: Entity framework: tracking, spatial grid, item entities, experience. Display entities, for holograms in `loam-kit`.
- 0.3.1: Combat: damage stages, health, hunger, death, respawn. Attack and interact entity events.
- 0.3.2: AI foundation: native pathfinding, goals and brains, spawning, mob caps.
- 0.3.3: Passive overworld mobs, one plugin each.
- 0.3.4: Hostile overworld mobs.
- 0.3.5: Nether mobs.
- 0.3.6: End mobs and the dragon fight.
- 0.3.7: Villagers, trading, raids.

## 0.4.x Redstone

- 0.4.0: Redstone in parity mode: vanilla update order, one region.
- 0.4.1: Pistons, observers, hoppers, droppers, rails, minecarts.
- 0.4.2: The technical behaviour test suite passes.
- 0.4.3: Performance-mode redstone as an alternative foundation (parity Tier 2, the admin must enable it).

## 0.5.x Survival complete

- 0.5.0: Loot tables, enchanting, anvils, smithing, brewing.
- 0.5.1: Advancements, statistics, recipe book.
- 0.5.2: Weather, day cycle, sleep, other mechanics.
- 0.5.3: Performance pass: stressor curves for the integrated foundations and the example clusters.

## 0.6.x Proxy and multiple instances

- 0.6.0: Proxy instance mode. Internal protocol with mTLS and signed identity.
- 0.6.1: External instances (Paper, vanilla). Velocity-compatible forwarding.
- 0.6.2: Cluster services: player data, chat across the cluster.
- 0.6.3: Failure handling: move players from a failed instance. Highly available proxies.

## 0.7.x Hardening

- 0.7.0: Operations: console, RCON, metrics, plugin profiler, backups, crash reports.
- 0.7.1: Security review.
- 0.7.2: Java SDK, if the Java to WebAssembly component toolchain is ready.
- 0.7.3: API freeze, documentation, migration guides, release candidates.

## 0.8.x World formats

- 0.8.0: Polar.
- 0.8.1: Slime.
- 0.8.2: Linear.

Formats in 0.8.x must fit the world-storage contract that 0.7.3 freezes.

## 1.0.0

Latest Java version only. WIT contracts frozen. Stressor curves published. Parity tiers published.
