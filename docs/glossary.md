# Glossary

Use these terms in all documents and APIs. Do not use "server" as a term: write "cluster" or "instance". (Crate and binary names from the protocol and status milestone, such as `orewyn`, keep their names.)

## Design terms

| Term | Meaning |
|---|---|
| Cluster | One or more instances. Players see a cluster as one server at one address. |
| Instance | One running game server or proxy. |
| Game instance | An instance that runs worlds and plugins. |
| Proxy instance | An instance that accepts client connections and routes them to game instances. |
| Service instance | An instance that keeps the data that the instances of a cluster share. |
| Outbox | The file of a game instance in which writes to the service instance wait until the service has made them, once and in order. |
| Epoch | The number of a writer of the service storage; a write with an older one than the stored one is refused. |
| Tracking | Deciding which entities each player sees and what to tell them when one changes. |
| Watcher | A player as tracking sees it: a position and a view distance. |
| Goal | One thing a mob may do, with a priority and the control flags it takes; a goal selector runs them. |
| Brain | The memories, sensors, activities and behaviours with which a mob chooses what to do. |
| Activity | A set of behaviours of a brain that may start while it is active, such as work or fight. |
| Mob cap | The most mobs of one category that the spawn cycle allows, for a world and near each player. |
| External instance | A game server in the cluster that does not use this platform, for example Paper. |
| Edge | The protocol layer: auth, adapters, client view, routing. |
| Link | The connection between two instances of a cluster: mutual TLS, a version handshake and framed messages (`orewyn::net::link`). |
| Cluster CA | The certificate authority of one cluster. A certificate from it makes an instance a member. |
| Instance name | The name of an instance in its certificate, such as `game-1`. |
| Identity token | A player identity signed by a proxy for one game instance, good once and for a short time. |
| Variant | One edition plus one protocol version, for example Java 1.21.4. |
| Adapter | The edge code for one variant. |
| World | A map plus its rules. A world is persistent or temporary. |
| Quasi-connectivity | A vanilla quirk: a piston, dropper or dispenser also counts the power that the block above it would get. A door reads both of its halves. |
| Section | 8 × 8 chunks (128 blocks): the unit of what is active. Not the same as a chunk section. |
| Dimension type | The vanilla description of a kind of world, such as `minecraft:the_nether`: its height, sky light, ceiling and ambient light. A world names one with `type`. |
| Chunk | A 16 × 16 column of blocks from the bottom to the top of a dimension, made of chunk sections, with heightmaps, light, block entities and a status. |
| Chunk section | 16 × 16 × 16 blocks, with block states and biomes in paletted containers. Always write "chunk section": "section" alone is the 8 × 8 unit. |
| Block update | A neighbour changed: vanilla's `neighborChanged`. A block may react, as a redstone component does. |
| Display entity | An entity that only shows a block, an item or a text, with its own size and rotation. It does not move by itself or collide. |
| Interaction entity | An invisible box that a player can click. |
| Falling block | A block in the air as an entity, such as sand without support. It becomes a block again where it lands. |
| Shape update | A neighbour changed: vanilla's `updateShape`. A block may change its state or break, as a fence joins or a torch falls. |
| Block behaviour | The rules of a block for placing it and for both updates, from a provider of `orewyn:block-behaviour/api`. |
| Status | How far a chunk has come: `empty`, `biomes`, `noise`, `surface`, `carvers`, `features`, `light`, `full`. |
| Game rule | A vanilla setting of a world, such as `minecraft:keep_inventory`, a boolean or a whole number. |
| Inhabited time | The ticks that players have stayed near a chunk, vanilla's `InhabitedTime`. |
| Local difficulty | The difficulty of a place, which grows with the days of the world, the moon and the inhabited time ([world rules](design/world-rules.md#local-difficulty)). |
| Weather level | How strong rain or thunder is, 0 to 1, fading towards the saved weather. |
| World border | The square, around a centre, outside which players are hurt; it can shrink or grow. |
| Collision shape | The boxes of a block state that stop a moving box. `cargo xtask extract-data` takes them from vanilla. |
| Loot table | A vanilla data file that says what a block, entity, chest or action gives: pools of weighted entries with conditions and functions ([loot](design/loot.md)). |
| Loot seed | The number that fixes what one loot table gives; 0 means the table's random sequence. |
| Random sequence | A named random source of a world, which continues from roll to roll ([loot](design/loot.md#random-sources)). |
| DataVersion | The number that vanilla writes into saved data for the version that wrote it, for example 2860 for 1.18. |
| Fixer | One step of the upgrade: what changes at one DataVersion. |
| Ticket | A reason to keep a chunk loaded: a player's view, in the overworld milestone. A chunk with no ticket unloads after `worlds.unload-delay` ticks. |
| Hot chunk, warm chunk | A hot chunk has its model in memory. A warm one is held packed, because nothing uses it, and any read makes it hot ([ADR-0537](adr/ADR-0537-a-chunk-nobody-uses-is-held-packed.md)). |
| Template | A named, read-only world that temporary worlds are created from, declared in config (temporary worlds milestone). |
| Copy (of a template) | A temporary world created from a template. It shares the template's chunks until it writes them. Not the same as a plugin copy. |
| Point of interest | A block that AI and travel look up by type, such as a bed, a workstation or a Nether portal, stored in `poi/` files. |
| Ticket of a point of interest | A free place at a point of interest: a claim takes one, a release gives it back. Not a chunk ticket. |
| Reference chunk | A chunk recorded from the vanilla server, to compare Orewyn's generation with (overworld milestone). |
| Damage stage | One reduction of a hit: armour, resistance, enchantments, absorption. Its inputs are fields that a plugin can change before the hit is applied ([ADR-0166](adr/ADR-0166-pure-combat-rules.md)). `orewyn:player/damage` carries them ([ADR-0266](adr/ADR-0266-melee-damage-is-a-kernel-pipeline-with-stage-events.md)). |
| Status effect | A timed effect on a living entity, such as poison or resistance, with a level (amplifier plus one) and a duration in ticks. |
| Active section | A section in the footprint of a player or a chunk ticket, or of a circuit that reaches into one. |
| Footprint | The sections that a player keeps active around its position. |
| Pool | The work-stealing threads that share the work of a tick. |
| Lane | The plugins that can reach each other through contracts. It has one inbox, and its calls run one at a time on the plugin threads. |
| Shard | The part of a world that one game instance owns. |
| Advancement | A goal in a tree, completed when its requirements are met; also how recipes are unlocked. |
| Criterion | One named condition of an advancement, completed by one trigger. |
| Recipe book | The unlocked recipes of one player and how its client shows them. A click on one lays its items into the grid or the furnace. |
| Trigger | A kind of thing that happens to a player, such as `inventory_changed`, that can complete criteria. |
| Fact | What a trigger event says, as neutral data. A missing fact leaves a condition undecided. |
| Statistic | A counter of one player, named by a type and a key. |
| Plugin | A unit that an admin installs. It may provide engine contracts, hear events, add commands and claim blocks, in any mix. |
| Native plugin | A plugin that is compiled into the instance. It updates only with a restart. |
| Engine contract | A contract that the core defines and calls, marked `orewyn:contract engine` in WIT, and that a plugin provides. A plugin cannot define one. |
| Contract | A WIT interface. Its scope is instance (synchronous) or cluster (asynchronous: the provider runs on the service instance). |
| Telemetry | The logs, metrics and traces that an instance produces, in the OpenTelemetry model ([telemetry](design/telemetry.md)). |
| Attribute | A named value on a log line, metric or span. Its name is in the registry. |
| Span | One timed operation; the spans of one cause form a trace. |
| OTLP | The OpenTelemetry protocol, over HTTP or gRPC, that sends telemetry to a collector or backend. |
| Kernel | The part of the core that owns the store, runs the tick loop and calls plugins. |
| Tick | One 50 ms step of the kernel loop (20 TPS). |
| Plugin copy | One instance of a plugin's WebAssembly code with its own memory. A trap replaces it. |
| Random tick | A tick of a block that the kernel picks at random in a chunk section, such as the one that grows a crop. |
| Scheduled tick | A tick that a block or fluid asked for, after a number of ticks. Chunk data keeps the ones that wait. |
| Handle | An opaque token the host issues for an entity. Plugins pass handles, never entity IDs. |
| Operator level | What a player may run, 0 to 4, as in vanilla: 0 for everyone, 4 for an operator that `op` made. |
| Named permission | A `vendor:name` that a plugin declares with the operator level it needs; the admin can change the level. |
| Manifest | The TOML that describes one plugin: ID, version, contracts, permissions, queries, events. |
| Cluster identity | The core ID of a player. It maps to a Java UUID or a Bedrock XUID. |
| Cluster services | Shared state for all instances in a cluster: player data, chat, economy. |

Rule: a cluster with more than one game instance must have one or more proxy instances.

## Protocol terms

| Term | Meaning |
|---|---|
| Clientbound | Sent from the instance to the client. |
| Serverbound | Sent from the client to the instance (the protocol's own word). |
| State | A protocol phase: handshake, status, login, configuration or play. Packet IDs are unique only within one state and direction. |
| Neutral type | A type that does not depend on one variant, such as a player profile. |
| Protocol version | The number a Java client sends in the handshake. Java 26.4.1 uses 779. |
| Schema | The TOML files in `schema/java/` that describe every packet. |
| Codegen | The build step that turns the schema into Rust code (`orewyn-codegen`). |
| VarInt, VarLong | Variable-length integers, 7 bits per byte, low bits first. |
| Network NBT | NBT whose root tag has no name. |
| Known packs | Data packs that both sides already have. Registry entries from a known pack are sent without data. |
| Forwarding | A proxy tells an instance who a player is (Velocity's "modern" forwarding), signed with a shared secret. |
| Offline mode | Login without a Mojang session check. For development only. |
| Online mode | Login with encryption and a Mojang session check. |
| Status ping | The event the edge raises when a client asks for the server list. Plugins decide the text, counts, sample and icon. |
| Void world | A world with no chunks. |
| Vanilla | The official game by Mojang. |
| Default world | The world that players join. The config names it; with no `[worlds]` table it is `orewyn:world`, a flat world of `orewyn:flat`. |
| Persistent world | A world from the config. It lives as long as the instance. |
| Temporary world | A void world that a plugin with `host:worlds/manage` creates and unloads at run time. |
| Swarm | The simulated players of the benchmark tool, one async task each, driving an instance over the protocol. |
| Scenario | One stressor run at several sizes, with the instance it needs and the groups of players ([reference](reference/bench.md)). |
| Behaviour | A script of steps (join, leave, ping, send, move) on a simulated player's clock. |
| Growth curve | The fit of the cost of a metric against the size of a scenario; its class is constant, linear or quadratic. |
| Gate | The check in `cargo xtask check` that fails on a worse curve, a counter or time rise over its margin, or a codec failure. |
| Management protocol | The vanilla Minecraft Server Management Protocol: JSON-RPC 2.0 over WebSocket, with a secret ([guide](guides/operations.md#management-protocol)). |
| Query | The vanilla UDP protocol that server lists and monitoring tools read an instance with ([guide](guides/operations.md#query)). Not a kernel query. |
| RCON | The vanilla remote console protocol: a password, then command lines ([guide](guides/operations.md)). |
| Recording | The inputs of every tick and a digest of its outputs, written by `[replay] record = true`; a replay runs it again with no network ([guide](guides/replay.md)). |
| Baseline | The unit costs of one machine, kept in `target/orewyn-bench/baselines/`; only `cargo xtask bench --accept` writes it. |
| Template | A starting crate for a plugin in `templates/`, copied by `cargo orewyn new`: `plugin`, `contract`, `provider` and `mob`. The commit checks build and test each one. |
| Skill | A folder in `skills/` with a `SKILL.md` that teaches an agent one part of building a plugin, an example that builds, and a `sources.toml` with fingerprints. `cargo xtask skills` checks it ([guide](guides/sdk/skills.md)). |
| Anvil | The world format of Java Edition: region files of chunk NBT, `level.dat` and `session.lock`. The module is `orewyn::storage::anvil`. |
| Linear | A region format that compresses the chunks of a region together. The storage `linear:storage`. |
| Polar | A compact world format of Hollow Cube: a whole world in one file, loaded at once. The storage `polar:storage`. |
| Region file | An Anvil file `r.<x>.<z>.mca` that holds 32 by 32 chunks in 4 KiB sectors. Not the same as a region of the kernel. |
| Test scenario | The inputs of a plugin test: seed, worlds, simulated players and what they do, other plugins, a number of steps, reloads. Not the benchmark's scenario ([guide](guides/sdk/testing.md)). |
| Observation log | What the players of a test scenario saw, sorted by step. Internal state is not in it ([ADR-0072](adr/ADR-0072-the-observation-log.md)). |
| Structure | A built thing that the generator places across chunks, such as a village or a stronghold. |
| Structure set | Vanilla's group of structures that share one placement: the chunks that may hold a start, and how one structure is drawn. |
| Structure start | One structure at one chunk, with its pieces. A chunk that a start reaches holds a reference to it. |
| Piece | One part of a structure start, with its bounding box. |
| Jigsaw | The vanilla system that builds a structure from template pieces joined at jigsaw blocks. |
| Item stack | Some items of one kind in one slot: the item, a count and its data components. |
| Data component | One named property of an item stack, such as `damage` or `custom_name`; a stack holds only those that differ from the item's defaults. |
| Container | A block with slots, such as a chest or a furnace. A plugin menu is not a container. |
