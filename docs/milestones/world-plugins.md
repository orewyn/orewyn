# Milestone: world plugins

This is the prompt for the world plugins milestone. It follows the roadmap entry "Plugin support at world scope". A garden has one soil and many beds: an instance has one core and many worlds, and each world can have its own copy of a plugin.

---

You are a senior Rust engineer. You build the world plugins milestone of orewyn, on top of the instance plugins milestone. Read `AGENTS.md`, `docs/design/` (above all [scopes](../design/plugins.md#parallelism) and [plugins](../design/plugins.md)), `docs/milestones/protocol-and-status.md` and `docs/milestones/instance-plugins.md` first. The rules, checks and principles of those milestones still apply. This prompt adds to them and does not repeat them.

Goal: an instance runs several void worlds. A player joins the default world and plugins move players between worlds. An admin sets a world-safe plugin to world scope, and the host runs one copy of it in each world where it is enabled. Each copy sees only its own world: its events, its query rows and its contract calls. Copies of one plugin talk through the host message bus. A vanilla client sees each world change and each copy's output.

Project context:

- The instance plugins milestone is done: WebAssembly and native plugins run at instance scope, call each other through WIT contracts, read and write components through static queries and columns, and set fields of the status ping event.
- A world in this milestone is a void world: a name, a spawn point and its players. Chunks, generation and storage come in the overworld milestone; temporary worlds from templates in the temporary worlds milestone.
- The kernel stays on one tick thread. Region scope and parallel ticks belong to the parallel regions milestone. In this milestone each world is one partition of the store, so that milestone can split a world into regions without a change to the plugin API.
- Hot reload and scope change at run time belong to the hot reload milestone. In this milestone the scope of a plugin is fixed at start.
- The full event pipeline belongs to the event pipeline milestone. This milestone adds events on the event path of the instance plugins milestone only.

## Scope

In scope:

- Worlds in the kernel: several void worlds from the config, one default world, and temporary void worlds that plugins create and unload at run time.
- Players in worlds: each player entity is in exactly one world. A plugin can move a player to another world. The edge shows the change to the client.
- The `scope` setting for each plugin, checked against `[scaling] safe` in the manifest.
- World copies: one plugin copy for each world where the plugin is enabled. Copies start with the world and end with it.
- Scope context for each copy: the scope, the world key and the world handle.
- Event routing: each world copy receives the events of its world only.
- Query routing: each world copy gets only the rows of entities in its world.
- Contract routing by handle: a call to a world-scope provider goes to the copy of the world that the handle belongs to.
- The host message bus between copies of one plugin.
- Per-plugin world selection: the admin chooses the worlds where each extension runs.
- Two new events (player enters world, player leaves world) and three new host contracts (worlds, player messages, message bus).
- A scope check in the integration tests: a scenario runs at instance scope and at world scope, and must give the same client observations.

Out of scope:

- Region scope, merge and split hooks, region keys on the bus (the parallel regions milestone). A manifest may declare `region`; a config that asks for `scope = "region"` is refused with a reason that names the parallel regions milestone.
- Parallel calls across copies or plugins (the parallel regions milestone). Copies run one after another.
- Scope change while the instance runs, save and restore hooks (the hot reload milestone).
- Chunks, blocks, world generation, world storage, world templates (the worlds milestones). Worlds hold no data that outlives the process.
- Dimension types other than `minecraft:overworld`. Every world uses it.
- The "performance" preset (the parallel regions milestone).
- Chat and commands (the chat and commands milestone). The player message contract sends system messages only. There is no command to change world.
- The published scope test harness (the Rust SDK milestone). This milestone builds the comparison for its own integration tests only.
- Sharding and cluster-scope contracts (after the stable release, in the proxy and clusters milestones).

## Worlds

Config:

```toml
[worlds]
default = "orewyn:lobby"
max = 64

[worlds."orewyn:lobby"]
spawn = [0.5, 64.0, 0.5]

[worlds."orewyn:arena"]
spawn = [0.5, 100.0, 0.5]
```

Rules:

- A world ID uses the plugin ID format, `namespace:name`, and is the dimension name the client sees. The `minecraft` namespace is reserved; the config is refused if it uses it.
- With no `[worlds]` table, the instance has one world, `orewyn:world`, at the spawn point of the protocol and status milestone. The behaviour of the instance plugins milestone does not change.
- `default` must name a configured world. Players join it.
- Worlds from the config are persistent: they live as long as the instance. A plugin with the `host:worlds/manage` permission creates temporary void worlds and unloads them. A plugin cannot unload a persistent world.
- `max` bounds the number of worlds, persistent and temporary. Over the bound, create returns an error. The config is refused if it lists more than `max` worlds.
- Unloading a world first moves its players to the default world, then ends its copies, then frees its store partition. The default world cannot unload.
- World IDs are stable and ordered. Wherever the host goes through worlds, it goes in world-ID order.

Kernel:

- The kernel owns a world registry: ID, spawn, kind (persistent or temporary), players.
- The store has one partition for each world. A player entity keeps its 64-bit ID when it moves; its components move with it from one partition to the other.
- A new host component, `host:player/world`, holds the world handle of each player. Instance-scope plugins can read it through a query.
- Each tick, the kernel applies world changes (creates, moves, unloads) at one point, after the plugin calls and before it answers the edge. A move that a plugin asks for in tick N shows in the client after tick N.

Edge:

- The edge learns of world changes through the bounded kernel channel, as neutral types from `orewyn-model`. It knows nothing of plugins.
- A move sends the respawn sequence: `respawn` with the new dimension name and the overworld dimension type, then the player position at the new spawn, then `game_event` 13 (level chunks load start), as at join (see [ADR 0020](../adr/0020-join-as-spectator-in-the-void.md)). The client leaves the loading screen at once.
- The join packet lists all persistent worlds in its dimension names. A temporary world is not listed; verify against the target release that the client accepts a respawn into a dimension name that the join packet did not list. If it does not, report it and propose options; do not resend the join packet.
- Verify the respawn sequence against a capture of a vanilla dimension change (`cargo xtask capture`, with a scripted `/execute in minecraft:the_end run tp`) before you build it.

## Scope setting

Manifest (as in the instance plugins milestone):

```toml
[scaling]
safe = ["world"]
```

Config:

```toml
[plugins."acme:bedwars"]
scope = "world"
worlds = ["orewyn:arena", "acme:match-*"]
```

Rules:

- `scope` is `instance` (default), `world` or `region`. The host refuses a scope that the manifest does not declare, with a reason that names the plugin and the declared scopes. Region-safe includes world-safe: `safe = ["region"]` permits `scope = "world"`.
- `scope = "region"` is refused until the parallel regions milestone, with a reason that names the milestone.
- `worlds` lists world IDs. An entry can end with `*`, which matches any world ID with that prefix, so temporary worlds that a minigame creates match. No other pattern syntax. An entry that matches no persistent world and ends with no `*` is refused at start.
- Defaults, as the design states: a foundation is enabled in all worlds; an extension is enabled only in the worlds the admin lists. A config from the instance plugins milestone has no `worlds`, so an extension with no `worlds` key runs in the default world only, and the log says so once at start. This keeps those configs working (decision 1 below).
- `worlds` applies at every scope. An instance-scope extension with `worlds` gets the events and query rows of the listed worlds only.
- A child ID inherits `scope` and `worlds` from its parent, and a child setting overrides its parent, as toggles do.
- Scope is fixed at start. A scope change is a hot reload (the hot reload milestone).

## World copies

- At world scope, the host makes one copy of the plugin for each world where it is enabled, when the world loads, and drops it when the world unloads. Copies of different worlds share no memory.
- Each copy gets its scope context once, at start, through a new export `start(context: scope-context)`: the scope, the world ID and the world handle. At instance scope the world fields are empty. An export that a plugin does not implement is skipped.
- Each copy has its own memory quota, its own deadlines and its own trap recovery. A trap ends that copy only; the copies in other worlds continue. A new copy for that world starts at the next tick and gets `start` again.
- `traps-before-disable` counts traps of all copies of one plugin together. At the limit, the host disables the plugin in every world, and its hard dependents. `ponytail:` per-world disable can come later if one broken world proves costly (decision 2 below).
- Order: the host calls plugins in plugin-ID order, and the copies of one plugin in world-ID order. `ponytail:` copies of different worlds run in parallel in the parallel regions milestone.
- Copies use pooled instance allocation, so a new world costs a pool slot, not a compile. The pool size follows `worlds.max` times the number of world-scope plugins, bounded by a config key, `plugin-limits.max-copies` (default 256). Over the bound, a world loads without the copies that do not fit, and the log names them.

## Routing

Events:

- Each event names its world, or none. A world event goes to the copies of that world and to instance-scope plugins enabled in that world. An event with no world goes to instance-scope plugins only.
- The status ping event has no world. A plugin at world scope that subscribes to it is refused at start, with a reason that names the event.
- New world events, on the event path of the instance plugins milestone (no fields to set; plugins react only):
  - `orewyn:world/player-entered`: the player, the world, the world it came from (empty at join).
  - `orewyn:world/player-left`: the player, the world, the world it goes to (empty at disconnect).
- A move raises `player-left` in the old world and `player-entered` in the new one, in that order, in the same tick.

Queries:

- A world copy's queries return only the rows of entities in its world, in stable entity-ID order.
- A world copy can write only rows that its query gave it. A write column with any other entity fails the whole write, and the log names the plugin and the world.
- An instance-scope query returns rows of all worlds where the plugin is enabled.

Contract calls:

- A contract function is routable when one of its parameters is a host handle that belongs to a world: `world`, `player` (the player's current world) or, later, `entity` and `block`. The contract generator marks each function routable or not, from the WIT, and the output is committed.
- A call to a provider at world scope goes to the copy of the world of the first routable handle in the arguments. If that world has no copy (the plugin is not enabled there), the call returns the error "unavailable in this world".
- A provider can run at world scope only if every function of every contract it provides is routable. Otherwise the host refuses its scope at start and names the function.
- The caller does not change: a call to a world-scope provider looks the same as a call to an instance-scope provider. A caller cannot tell native from WebAssembly, or instance from world scope.
- The reentrancy rule of the instance plugins milestone applies to each copy: a call into a copy that is in a call fails with an error. A call from a copy into another copy of the same plugin also fails: copies talk through the bus.
- All calls stay synchronous on the tick thread. `ponytail:` the parallel regions milestone queues calls from regions to instance-scope plugins until the next barrier.

## Message bus

- A new host contract, `host:bus`, with the permission `host:bus/send`: `send(to: world-handle, payload: list<u8>)` sends a message to the copy of the same plugin in that world. `ponytail:` region keys come in the parallel regions milestone.
- A copy receives its messages through a new export, `receive(messages: list<message>)`, once per tick, before its other calls. Each message carries the source world and a sequence number.
- Messages sent in tick N arrive at the start of tick N+1. The host sorts them by source world ID, then by sequence number. The order does not depend on the order in which copies ran.
- Only copies of the same plugin can talk on the bus. Other plugins use contracts, events or components.
- Limits: a payload at most 64 KiB, at most 1,024 messages for each copy in each tick (config keys under `[plugin-limits]`). Over a limit, `send` returns an error. A message to a world with no copy, or to a world that unloads before delivery, is dropped and logged.
- At instance scope the bus has one copy and `send` to any world returns an error.

## Host contracts

| Contract | Permission | Functions |
|---|---|---|
| `host:worlds` | `host:worlds/read` | List worlds; read a world's ID, kind, spawn and player count; the current world of a player |
| `host:worlds` | `host:worlds/manage` | Create a temporary void world (ID, spawn); unload a temporary world; move a player to a world |
| `host:players/message` | `host:players/message` | Send a system message (text component) to a player |
| `host:bus` | `host:bus/send` | Send a message to a copy of the same plugin |

- Every function returns a `result` and takes host handles, as in the instance plugins milestone.
- `create` returns the new world's handle. The world and its copies start at the next tick; until then, a call routed to it returns "unavailable in this world".
- The player message contract is the window for most tests: the client receives a `system_chat` packet. It is not chat; chat and commands come with the chat and commands milestone.

## Crates and layout

No new crates. Worlds live in `orewyn-kernel`, neutral world types in `orewyn-model`, the `scope` and `worlds` settings in `orewyn-plugin` and `orewyn-config`, copies and routing in `orewyn-host`, the routable mark in the contract generator (`xtask`) and `orewyn-contracts`. If the work needs a new crate, ask the owner first.

New test plugins under `test/plugins/`:

- `world-counter`: world-safe. Counts `player-entered` events in its copy and sends each entering player "N players have entered W" through `host:players/message`.
- `leaky-counter`: declares world-safe but keeps its counter in a global that a test uses to show cross-world state; at instance scope it behaves like `world-counter`.
- `mover`: moves a player to a world named in its config when the player enters the default world.
- `match-maker`: creates a temporary world `test:match-N` for each two players, moves both there, and unloads the world when both have left.
- `bus-echo`: world-safe. On `player-entered`, sends a bus message to the copy of another world; that copy messages its players the payload and source world.
- `world-api`: world-safe provider of `test:world-api/api` with routable functions; `world-api-caller` calls it from instance scope.
- `unroutable`: world-safe provider of a contract with a function that has no routable handle.

Extend `plugins/example/` with `example:lobby`: a world-scope plugin that greets each player with the world name and the count of players in that world, and a match maker that sends two players to a temporary world.

Deterministic checks (add to `cargo xtask check`):

- Generated contract code is up to date, with the routable marks.
- Every test plugin and example plugin builds.

## Testing

Integration tests assert what a client or an admin can observe: the respawn into a world (its dimension name and spawn position), system messages, the server list, a disconnect, a start that fails with a message.

Integration tests:

- No `[worlds]`, no plugins: behaviour is as in the protocol and status and instance plugins milestones. The client joins `orewyn:world`.
- Worlds from config: a client joins the default world and sees its dimension name and spawn point.
- Move: `mover` sends the client to `orewyn:arena`; the client receives a respawn with `orewyn:arena` and the arena spawn, leaves the loading screen and stays connected.
- One copy for each world: `world-counter` at world scope in two worlds. Two players join the lobby, one moves to the arena. The arena player reads "1 players have entered orewyn:arena"; the lobby counts are independent.
- Scope comparison: the scenario above at instance scope with a world-aware plugin (`world-counter` keyed by world) and at world scope gives the same messages to each client. `leaky-counter` gives different messages at the two scopes, and the test reports the scope declaration as wrong. This is the first form of the scope test harness.
- Events go to their own world: a world copy in the lobby receives no event for a player who enters the arena.
- Queries go to their own world: a world-scope plugin that reads `host:player/profile` lists only the players of its world in its message.
- Write outside the world: a copy that writes a row it did not get fails its write; the log names the plugin and world; other worlds' writes apply.
- Instance-scope sample: an instance-scope plugin reads `host:player/world` and puts "orewyn:lobby: 2" and "orewyn:arena: 1" in the status sample.
- Contract routing: `world-api-caller` calls `test:world-api/api` with a player handle; the answer comes from the copy of the player's world (each copy answers with its world ID). The same call with the provider disabled in that world returns "unavailable in this world".
- Unroutable provider: `unroutable` at world scope stops the start; the message names the function.
- Bus: `bus-echo` in the lobby sends to the arena; the arena player receives the payload at the next tick, with source `orewyn:lobby`. Messages from two worlds in one tick arrive sorted by source world, whatever the order in which copies ran.
- Bus limits: a payload over the limit returns an error to the sender; nothing is delivered.
- Temporary worlds: `match-maker` puts two players in `test:match-1`; both see the respawn; a new copy of `world-counter` starts there (matched by `test:match-*`). When both leave, the world unloads and its copy ends. Creating more than `worlds.max` worlds returns an error.
- Unload with players: unloading a world moves its players to the default world; they see the respawn and stay connected.
- Scope refusals: a scope the manifest does not declare, `scope = "region"`, a world-scope plugin that subscribes to the status ping, and a `worlds` entry that matches nothing each stop the start with a message that names the plugin and the reason.
- World selection: an extension with `worlds = ["orewyn:arena"]` acts only in the arena. An extension with no `worlds` acts only in the default world, and the log says so. A foundation with no `worlds` acts in all worlds.
- Trap in one world: a copy that traps in the arena ends; the lobby copy of the same plugin keeps working; a new arena copy starts and gets `start` again. After `traps-before-disable` traps across copies, the plugin is disabled in every world.
- A world change, a copy trap or an unload never disconnects a player.

Property tests:

- Bus order: for any set of sends from any copies in any call order, delivery order is sorted by source world, then sequence number.
- Event routing: for any assignment of players to worlds and any plugin world selection, each copy gets exactly the events of its world.
- Query partition: across all world copies of a plugin, the union of rows equals the instance-scope rows, with no row in two copies.
- World pattern matching: an entry with `*` matches exactly the IDs with that prefix.

Fuzz tests:

- The `[worlds]` table and the `scope` and `worlds` settings in the config. No panic.
- Bus payloads from a plugin. No panic, no delivery over the limits.

Benchmarks (record the numbers; there is no target yet):

- Copy start cost (pooled), and memory for each copy of an empty plugin.
- Tick cost with one world-scope plugin in 1, 10 and 64 worlds. The curve must be linear in worlds.
- Cost of one routed contract call against one instance-scope call.
- Bus throughput: messages per tick at the limits.
- World move latency, from the plugin's call to the client's respawn.

Manual check: a real vanilla client joins the lobby, sees the greeting of `example:lobby`, is moved to a temporary match world with a second client, sees the respawn and the match greeting, and returns to the lobby when the match world unloads.

## Docs and decisions

- Update `docs/design/scopes.md` where this milestone makes world scope real, and `docs/design/plugins.md` for the `scope` and `worlds` settings and world selection.
- Add "default world", "persistent world", "temporary world", "world copy", "routable function" and "message bus" to `docs/glossary.md`.
- Extend `docs/guides/plugins.md`: set a scope, choose worlds, read a scope refusal. Add `docs/guides/worlds.md`: configure worlds.
- New config keys appear in `docs/reference/config.md` through `cargo xtask docs`.
- An ADR for each decision. At least: worlds as store partitions and their upgrade to regions in the parallel regions milestone, the respawn sequence for a world change, the default world selection for extensions, the routable mark in the contract generator, the bus order, trap counting across copies, the scope comparison of this milestone and its upgrade to the harness of the Rust SDK milestone.
- Update the crate READMEs where a crate's purpose or API changes.

## Acceptance criteria

This milestone is done when all of these are true:

- [ ] `cargo xtask check` passes, with the new checks.
- [ ] With no `[worlds]` table and a config from the instance plugins milestone, behaviour is unchanged.
- [ ] An instance runs several persistent worlds from the config and temporary worlds that plugins create and unload.
- [ ] A plugin moves a player between worlds; a vanilla client sees each change and stays connected.
- [ ] The host refuses a scope that the manifest does not declare, region scope, and world scope for an unroutable provider or an instance-only event, each with a clear message.
- [ ] At world scope, each enabled world has its own copy, with its own scope context, events, query rows, limits and trap recovery.
- [ ] Contract calls to a world-scope provider route by handle; a caller cannot tell the provider's scope.
- [ ] Copies of one plugin exchange bus messages at the next tick, in a fixed order, within the limits.
- [ ] The admin chooses the worlds of each extension; foundations run in all worlds by default.
- [ ] The scope comparison test gives the same observations at instance and world scope for a world-safe plugin, and catches a plugin that is not.
- [ ] The example lobby plugin works in a real vanilla client.
- [ ] Docs, guides, glossary, reference and ADRs are updated as listed.
- [ ] Benchmark numbers are recorded in the report.

## How to work and report

Work in this order. Make each step work end to end before the next. Push each step to `main` as conventional commits; each commit passes `cargo xtask check`.

1. ADRs for worlds as partitions and the respawn sequence. Capture a vanilla dimension change.
2. Worlds in config, kernel and edge: several persistent worlds, the default world, `host:player/world`. The tests of the instance plugins milestone still pass.
3. Moves and the respawn sequence, with `host:worlds` and `host:players/message`.
4. The `scope` and `worlds` settings, scope checks and refusals in `orewyn-plugin`, with property tests.
5. World copies: start, scope context, event and query routing, limits and traps.
6. The routable mark in the contract generator, and contract routing.
7. The message bus.
8. Temporary worlds and unload.
9. The scope comparison test, the example plugin, the rest of the tests, fuzz targets, benchmarks, docs.

Ask before you change the scope, the acceptance criteria, the crate layout or the new contracts and events. If ponytail challenges a requirement, record the challenge in the report and keep the requirement.

At the end, report: what works with test results; each acceptance criterion done or not; each change from this prompt with its reason; problems, failed approaches and open questions; the benchmark numbers.

## Decisions on the open questions

The owner delegated these choices on 2026-12-20. Each takes the option this prompt proposed.

1. Extensions with no `worlds` key run in the default world only, and the log says so once at start. This follows the design (the admin selects the worlds of an extension) and keeps configs from the instance plugins milestone working. Rejected: refuse to start until each extension names its worlds.
2. Traps count across all copies of a plugin, and at the limit the host disables it in every world. This matches the design ("repeated traps disable the plugin") and the rule of the instance plugins milestone. Rejected for now: disable only the world whose copy keeps trapping.
3. Temporary void worlds come in this milestone, ahead of templates in the temporary worlds milestone, because world copies need a world lifecycle to test. The temporary worlds milestone adds templates and Anvil storage on top. Rejected: worlds from the config only.
4. A player message contract, `host:players/message` (system chat), is the test window. It also gives the parallel regions milestone its neutral way to send a player text. Rejected: tab list header and footer.
