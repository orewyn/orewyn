# Plugins

## What exists for instance plugins

The [instance plugins milestone](../milestones/instance-plugins.md) builds the plugin host. It works for one event, the server list ping, and for the data access of [data-model](data-model.md). Guide: [plugins](../guides/plugins.md).

- `orewyn::plugin::host` (the crate `orewyn-host`) runs WebAssembly components in Wasmtime 52 ([ADR-0193](../adr/ADR-0193-one-copy-of-the-heavy-dependencies.md)): a pooling allocator, an epoch clock of 1 ms that moves only while a plugin call runs ([ADR-0118](../adr/ADR-0118-ticks-cost-what-changed.md), [ADR-0314](../adr/ADR-0314-the-epoch-clock-dozes-between-calls.md)), NaN canonicalisation off ([ADR-0570](../adr/ADR-0570-nan-bits-are-the-processors.md)), relaxed SIMD off, a 256 KiB stack, and one store with a memory limit for each plugin copy.
- A package is a component with an `orewyn:manifest` custom section that holds one or more manifests ([ADR-0024](../adr/ADR-0024-manifest-in-a-custom-section.md)). Each plugin ID gets its own copy of the component, and `init(id)` tells it which plugin it is. A package holds at most 256 manifests, in a section of at most 1 MiB ([ADR-0715](../adr/ADR-0715-a-package-holds-at-most-256-manifests.md)).
- The host reads the imports of a component and links only what the manifest declares and the admin approved. `host:log/log` needs `host:log/write`; a contract needs a `requires` or `optional` entry. Each function of an import of a host contract must be one that the contract has: a component declares these names itself. Anything else fails to link, with the reason in the log.
- `init` returns what the code uses (components it reads, contracts it calls). The host refuses a plugin that uses more than its manifest declares.
- Deadlines: a soft deadline logs, the hard deadline is the longest that the tick waits for a call that it needs at once, and the hang deadline traps the call. A trap, a memory-limit failure or an error ends in a new copy and a trap count. A plugin that keeps trapping is paused, unless it is critical ([ADR-0663](../adr/ADR-0663-a-plugin-that-keeps-trapping-is-paused.md)).
- Contracts come from WIT. The build writes a trait, an adapter and a proxy for each contract, so a native provider and a WebAssembly provider look the same to a caller ([ADR-0026](../adr/ADR-0026-contract-generator-output.md), [ADR-2599](../adr/ADR-2599-generated-contract-code-is-built.md)). Every contract function returns `result<_, string>`. A provider that is busy (in a call already) gives its caller an error, so callbacks use events.
- Native plugins use the same manifest and registry through the `NativePlugin` trait in `orewyn::plugin::host`.
- Handles are records `{slot, generation}`, not WIT resources ([ADR-0030](../adr/ADR-0030-handles-and-no-std-guests.md)).
- Not yet (at that milestone): hot reload, the full event pipeline ([ADR-0027](../adr/ADR-0027-tick-loop-and-channels.md)), SDKs, a plugin repository.

## What exists for world plugins

The [world plugins milestone](../milestones/world-plugins.md) adds worlds. A plugin runs once and serves all of them ([Worlds and plugins](#worlds-and-plugins)). Guide: [worlds](../guides/worlds.md), and [plugins](../guides/plugins.md) for the settings.

- New events `orewyn:world/player-entered` and `orewyn:world/player-left`, and new host contracts `host:worlds/read`, `host:worlds/manage` and `host:players/message`, each with a permission of the same name.
- The player control milestone adds the host contracts `host:clients/read` (game mode, abilities, client information, latency; [ADR-0091](../adr/ADR-0091-client-information-and-latency.md)) and `host:clients/manage` (kick, setback teleport, game mode, abilities). A setback drops the client's moves until the client confirms it ([ADR-0089](../adr/ADR-0089-host-clients-and-the-setback-rule.md)). `host:settings/read` gives a plugin its own folder, `plugins/<namespace>.<name>/`: the values of its settings file in TOML, JSON or YAML ([ADR-2814](../adr/ADR-2814-plugin-settings-can-be-json.md), [ADR-2816](../adr/ADR-2816-plugin-settings-can-be-yaml.md)), its files and their nested values ([ADR-0219](../adr/ADR-0219-a-folder-for-each-plugin.md)). `host:settings/write` adds keys that are not set, and a change on disk reaches the plugin without a restart ([ADR-0373](../adr/ADR-0373-nested-settings-and-changes.md)).
- The client events milestone raises events for what a client does ([ADR-0103](../adr/ADR-0103-client-events.md)): `orewyn:player/move` for each movement packet, which a plugin can cancel to set the client back, and `orewyn:player/pong` for the answer to `ping` of `host:clients/manage`.
- The movement milestone checks each move after the plugins' decisions in worlds with physics ([ADR-0150](../adr/ADR-0150-movement-validation-behind-the-movement-event.md)): a plugin sees every move in its decide handler, a move that the instance refuses reaches no react handler, and it sets the client back as a cancelled one does. No plugin can make the instance accept a refused move. It adds `send-payload` to `host:clients/manage`, at most 32767 bytes ([ADR-0153](../adr/ADR-0153-custom-payload-limit.md)).
- The movement milestone also adds `collide` to `host:blocks/read` (how far boxes get in a world with physics) and `stance` to `host:clients/read` (sneaking, sprinting, swimming, gliding); both may run in decide, so a plugin can judge a move before it happens. `start gliding` counts only for a player who wears a glider.
- `orewyn:player/connection` tells a plugin how healthy each player's connection was in a tick: packets by neutral kind, bytes, the largest burst, dropped packets and why, the used share of the packet budget and keep-alive timing ([ADR-0485](../adr/ADR-0485-connection-health.md)).
- A click that a plugin puts in a message is the `message-click` event: the client gets a number, and what it stands for stays with the connection ([ADR-0357](../adr/ADR-0357-message-clicks.md)).
- A `custom` click event of a sign, or of a dialog or text that is none of the instance's own, is the `custom-click` event, and a plugin command that a sign runs is the `command` event with the sign ([ADR-0469](../adr/ADR-0469-signs-reach-plugins.md)).
- `host:dialogs/write` shows any vanilla dialog; a click that answers is the `dialog-answer` event, taken only for a dialog that was shown. A button that runs a command runs it as the player and needs no permission of its own: the client asks first when the command needs an operator level ([ADR-0342](../adr/ADR-0342-plugin-dialogs.md), [ADR-0388](../adr/ADR-0388-every-kind-of-dialog.md), [ADR-0439](../adr/ADR-0439-the-client-asks-before-a-click-runs-an-operator-command.md)).
- `host:vibrations/listen` puts listeners in blocks and in mobs and tells the plugin the vibrations of the world, with vanilla's frequency, delay and quiet ([ADR-0694](../adr/ADR-0694-a-kernel-service-for-vibrations.md)).
- `host:vanilla-data/read` gives a plugin the files of the extracted vanilla data, in a call, a generator and a job ([ADR-0557](../adr/ADR-0557-plugins-read-the-vanilla-data.md)). It also gives the block registry that the instance holds, so that a plugin parses no block report ([ADR-3336](../adr/ADR-3336-the-host-hands-plugins-the-block-registry.md)).
- `host:cache/use` gives the copies of a plugin one cache of bytes, so that the copies of a generator compute a value once ([ADR-0596](../adr/ADR-0596-the-copies-of-a-plugin-share-a-cache.md)).
- A generator plugin may also provide `orewyn:world-gen/structures` to be searched and to place structures, and reads old chunks with `host:old-chunks/read` ([ADR-0558](../adr/ADR-0558-plugin-generators-answer-searches.md)). One that provides `orewyn:world-gen/tiles` takes up to 4 chunks of a writing step in one call ([ADR-0739](../adr/ADR-0739-writing-steps-run-in-tiles.md)).
- A generator plugin may also provide `orewyn:world-gen/biomes`, the biomes at positions that it is given. `host:blocks/read.fetch-biomes` asks it beside the tick, also for ground that was never generated, and the answer is a later message. `orewyn:loot/map` tells plugins of each treasure or explorer map that a loot roll makes, so that a plugin can draw its biome preview ([ADR-3208](../adr/ADR-3208-a-plugin-draws-the-biome-preview-of-a-loot-map.md), [ADR-3273](../adr/ADR-3273-a-generator-gives-biomes-through-an-interface-of-its-own.md)).
- `host:dialogs/write` also opens a written book and a sign editor with nothing in the world; what is typed is the `sign-answer` event ([ADR-0377](../adr/ADR-0377-books-and-sign-editors-with-nothing-in-the-world.md)).
- `host:resource-packs/write` offers a player resource packs in play and removes them; the client's status is the `resource-pack` event ([ADR-0341](../adr/ADR-0341-plugin-resource-packs.md)).
- The client events milestone adds `host:menus/write` (a chest screen with named items; a click moves nothing; `menu-click` and `menu-closed` events; [ADR-0099](../adr/ADR-0099-plugin-menus.md)) and `operator-level` in `host:clients/read`, from `ops.json` ([ADR-0100](../adr/ADR-0100-operator-levels.md)).
- `host:recipes/read` says what the recipes of the instance make of an item in a furnace or on a campfire, so a claimed station can take the recipes of other plugins ([ADR-0666](../adr/ADR-0666-plugins-ask-what-recipes-make.md)).
- `host:advancements/read` lists the advancements of the instance with their parents and criteria, so a plugin can grant or revoke a part of a tree ([ADR-0824](../adr/ADR-0824-plugins-list-advancements.md)).
- `host:menus/write` also shows menus on other vanilla screens, raises `menu-text` for the anvil's field and opens stations with no block ([ADR-0443](../adr/ADR-0443-menu-screens-and-stations.md)).
- `host:menus/write.open-trades` shows the trade screen of a mob of the plugin, `open-trades-on` that of any entity, and `menu-trade` says what was bought ([ADR-0724](../adr/ADR-0724-plugins-open-the-trade-screen-of-a-mob.md), [ADR-0741](../adr/ADR-0741-plugins-trade-with-any-entity.md)).
- A menu can have slots that the player fills and empties; the kernel holds them and gives them back when the menu closes ([ADR-0444](../adr/ADR-0444-open-menu-slots.md)).
- `orewyn:world/item-flow` tells plugins where items come from and where they go ([ADR-0487](../adr/ADR-0487-item-flow-is-a-count-of-the-owners.md)); items inside items are counted and every source is named ([ADR-0522](../adr/ADR-0522-every-source-of-an-item-is-named.md)).
- `host:maps/write` makes a blank map of a world, so a plugin turns a used empty map into a filled one; the core does not ([ADR-0764](../adr/ADR-0764-a-plugin-makes-the-new-map.md)). It also draws into the saved drawing, or over it for one player, puts cursors on a map and reads what the map shows; `orewyn::maps::MapCanvas` turns text and pictures into map colours in the guest ([ADR-0770](../adr/ADR-0770-plugins-draw-on-maps.md)).
- `host:tests/run` runs, resets, clears and stops the game tests of data packs and answers how each run ended ([ADR-0822](../adr/ADR-0822-plugins-run-the-tests-of-data-packs.md)).
- `host:inventory/read` and `host:inventory/write` read and change what players carry and what containers hold, and `host:menus@0.2.0` shows any item component ([ADR-0339](../adr/ADR-0339-plugins-change-inventories.md)).
- `host:entities/read` and `write` spawn, read, move and remove entities of a plugin and attach its components to them; `orewyn:world/entity-spawned` and `entity-removed` tell of every entity that is no player, NPC or falling block ([ADR-0265](../adr/ADR-0265-plugin-entities.md)). `placed`, `turn-stand`, `dress-stand` and `set-frame` reach the placed entities, carts and boats by UUID ([ADR-0518](../adr/ADR-0518-plugins-name-placed-entities-by-uuid.md)). `spawn-item`, `spawn-experience` ([ADR-0747](../adr/ADR-0747-plugins-drop-experience-as-orbs.md)), `spawn-projectile`, `spawn-minecart`, `spawn-minecart-from` ([ADR-2727](../adr/ADR-2727-a-plugin-places-a-minecart-from-its-item.md)), `clouds` and `set-cloud-radius` ([ADR-3618](../adr/ADR-3618-plugins-shrink-effect-clouds.md)), `items`, `carts`, `take-item`, `move-item-into` and `push-cart`, with `host:blocks/write.spawn-tnt` and `spawn-falling-block`, make and reach what the core runs ([ADR-0692](../adr/ADR-0692-what-plugins-make-belongs-to-the-core.md)).
- `host:nbt` reads and changes the NBT of entities, players and command storage by path ([ADR-0727](../adr/ADR-0727-plugins-read-and-change-data-as-nbt.md)).
- `host:nbt/path` runs the same paths on a value that the plugin holds, such as the NBT of a block entity, and shows it as vanilla does ([ADR-0769](../adr/ADR-0769-plugins-use-nbt-paths-on-values-they-hold.md)).
- `host:entities/any` acts on any player or entity by UUID, with a permission of its own ([ADR-0642](../adr/ADR-0642-plugins-act-on-any-entity.md)), and reads and changes their tags ([ADR-0672](../adr/ADR-0672-plugins-tag-any-entity.md)).
- `host:scoreboard` reads and changes the scoreboard of the instance, which every player and every selector share ([ADR-0719](../adr/ADR-0719-the-instance-keeps-the-scoreboard.md)), and its teams ([ADR-0742](../adr/ADR-0742-the-instance-keeps-the-teams.md)).
- `host:entities/write.describe` sets the entity data of display and interaction entities as named values that the host checks against the type ([ADR-0261](../adr/ADR-0261-display-entity-data.md)).
- `host:npcs/write` spawns NPCs: entities that no client controls, players ([ADR-0206](../adr/ADR-0206-player-npcs.md)) or any other kind ([ADR-0382](../adr/ADR-0382-npcs-of-any-entity-kind.md)).
- The overworld milestone adds `host:blocks/read`: block states by name, blocks, biomes and heights of loaded chunks, from a snapshot that the kernel publishes ([ADR-0101](../adr/ADR-0101-host-blocks-read.md)).
- `host:views/read` says which view a plugin reads, moves it to the newest and keeps one across calls; `host:schedule/timers.after-applied` waits for a write to show ([ADR-0578](../adr/ADR-0578-plugins-read-a-published-view.md)).
- What plugins ask for may arrive while the kernel takes in what they asked before. Until a view shows it, a taken change keeps its reservation and `host:data` reads its value; the limits of a tick count by tick, not by take ([ADR-0660](../adr/ADR-0660-taken-changes-stay-readable.md)).
- The breaking and placing milestone adds `host:blocks` 0.2.0: `fetch` reads chunks that are not loaded, without loading them into the world, and `light` and `block-entities` join the reads ([ADR-0231](../adr/ADR-0231-plugins-fetch-unloaded-chunks.md)).
- The breaking and placing milestone adds `set-block-entities` and `wake` to `host:blocks/write`, and the SDK splits large builds over ticks ([ADR-0216](../adr/ADR-0216-large-builds-by-plugins.md)).
- The breaking and placing milestone adds `host:blocks/write`: bounded batches of blocks, with or without neighbour updates ([ADR-0148](../adr/ADR-0148-plugin-block-writes-are-bounded-batches.md)).
- The client events milestone adds the interaction and payload events of a client ([ADR-0098](../adr/ADR-0098-interaction-and-payload-events.md), [events](events.md#interaction-and-payload-events)).
- The inventories milestone adds `orewyn:player/container-click` for clicks in the player's inventory and in containers, which a plugin can cancel; `container-open`, `container-craft` and `container-drag` are cancellable and `container-close` is react only ([ADR-0218](../adr/ADR-0218-screen-events-of-the-kernel.md)).
- The chat and commands milestone adds the events `orewyn:player/chat` ([ADR-0155](../adr/ADR-0155-unsigned-chat.md)) and `orewyn:player/command`, plugin commands declared in code with `#[orewyn::command]` ([ADR-0187](../adr/ADR-0187-commands-are-declared-in-code.md)), named permissions in the manifest, `has-permission` in `host:clients/read` ([ADR-0157](../adr/ADR-0157-one-command-registry.md)).
- A plugin declares a named permission with an operator level, or with none, and `host:permissions/read` lists them all ([ADR-3532](../adr/ADR-3532-a-permission-needs-no-operator-level.md)).
- A regular expression in `[plugin.named-permission-patterns]` registers a family of permissions, which is matched when somebody asks and never expanded ([ADR-3536](../adr/ADR-3536-permissions-by-regular-expression.md)).
- `host:permissions/write` lets a permission plugin allow and deny named permissions to single players; commands and `has-permission` follow it, by name, with `*` or by regular expression ([ADR-3537](../adr/ADR-3537-allow-and-deny-by-regular-expression.md)), and the operator level decides where it says nothing ([ADR-3528](../adr/ADR-3528-plugins-allow-and-deny-permissions-to-players.md)). A player waits for such a plugin, which `orewyn:world/permissions-wanted` asks ([ADR-3531](../adr/ADR-3531-a-player-waits-for-the-permission-plugin.md)).
- The chat and commands milestone adds `time` to `host:worlds/read`: the time of day of a world ([ADR-0221](../adr/ADR-0221-world-time-in-vanillas-files.md)).
- The plugin display milestone adds `host:display/write`: styled messages, the action bar, titles, boss bars, the sidebar, teams and particles, with styled text in the text wire form ([ADR-0094](../adr/ADR-0094-host-display.md)).
- `host:display/write.server-links` and its siblings set the links of the pause menu for one player or everyone ([ADR-0381](../adr/ADR-0381-plugins-set-server-links.md)).
- `host:display/write.particles` shows a batch of particles with options and velocities, for effects built from `orewyn::particles` ([ADR-0205](../adr/ADR-0205-particle-batches.md)).
- `host:http/serve` lets a plugin answer HTTP requests that the instance takes for it ([ADR-0232](../adr/ADR-0232-plugins-serve-http-through-the-instance.md)).
- `host:telemetry/write` takes log lines with attributes, metrics and spans of a plugin, under its own namespace and within limits ([ADR-0545](../adr/ADR-0545-plugins-record-telemetry-through-the-host.md)).
- `host:jobs/run` runs a long calculation beside the tick, in a fresh copy of the plugin that sees no world; the result arrives like a bus message ([ADR-0355](../adr/ADR-0355-jobs-run-plugin-code-beside-the-tick.md)).
- `host:http/send` lets a plugin send HTTP requests to the hosts that the admin lists for it ([ADR-0374](../adr/ADR-0374-plugins-send-http-requests.md)).
- `host:schedule/timers` runs a plugin's code later or on a repeat: named timers that the host keeps and delivers like bus messages ([ADR-0354](../adr/ADR-0354-plugin-timers.md)).

Before the instance plugins milestone, the only preparation was the edge boundary: the edge turns Java packets into neutral types, so the plugin host never sees Java packet types.

All plugins are of one kind and use the same manifest, ID format and toggles. What a plugin does is what it registers: it may provide engine contracts, hear events, add commands and claim blocks, in any mix ([ADR-0594](../adr/ADR-0594-one-kind-of-plugin.md)). A manifest that still has the key `kind` loads, and one warning says to remove it.

A plugin runs as WebAssembly or as native code:

| Attribute | WebAssembly | Native |
|---|---|---|
| Who may write it | Any developer | First party, or third party if the admin approves |
| Update | Hot reload | Restart |

An engine contract is a contract that the core defines and calls. It is marked `orewyn:contract engine exclusive` or `orewyn:contract engine shared` in the WIT of Orewyn; a plugin cannot define one ([ADR-0076](../adr/ADR-0076-the-engine-mark-in-wit.md)). Any developer can write a provider.

- A plugin can provide several engine contracts, and other contracts beside them.
- Two providers of an exclusive engine contract stop the start; the message names both. Disabling a plugin that provides several engine contracts disables all of them.
- One ID fits an engine part and game logic that share state and are always on together. Several IDs under one parent in one crate fit a case where an admin must be able to turn the game logic off and keep the engine.

`test/plugins/engines` shows the one-ID layout. There are two test engine contracts, `test:engine-motion/api` and `test:engine-collision/api`; the first real one comes in the overworld milestone.

## Worlds and plugins

A plugin is on for the whole instance or off ([ADR-0595](../adr/ADR-0595-plugins-run-on-the-whole-instance.md)). Every plugin gets the events, rows and calls of all worlds, temporary ones included. Its block claims hold in all of them. Events and rows say which world they are from.

A plugin that is meant for some worlds decides that in its own code. If the admin should choose the worlds, the plugin reads a setting of its own ([example](../guides/sdk/scopes.md#choose-worlds-in-the-plugin)). The settings of a world, such as its generator, physics, light and storage, belong to the world.

## Parallelism

What runs in parallel:

- The kernel runs on a work-stealing thread pool. With 1 core there is 1 worker and no lock cost ([ADR-0058](../adr/ADR-0058-the-single-worker-path.md)).
- Plugins run on threads of their own, `plugins.threads` of them, beside the thread of the ticks and at a lower priority. Different plugins run in parallel. Plugins that call each other share a lane with one inbox, and its calls run one after another in the order in which they were posted, so they need no locks ([ADR-0790](../adr/ADR-0790-plugins-run-on-threads-with-inboxes.md)).
- Heavy jobs run as pool jobs: compression, pathfinding, loading, saving. Generation and lighting run on threads beside the ticks ([ADR-0550](../adr/ADR-0550-chunks-are-made-beside-the-ticks.md)).
- I/O threads encode and compress packets.
- Plugins cannot start threads.

The kernel reaches a plugin only with a message that gets an answer: the tick and its events, the calls of claimed blocks, the mobs and the calls of a reload. Each call into a plugin has a number that rises, and a change that the plugin queues carries it ([ADR-0661](../adr/ADR-0661-a-call-to-a-plugin-is-a-message.md)). The messages run on the thread that sends them.

One plugin handles its calls one at a time, so a plugin with heavy work for many worlds does it on one core. Generators and jobs are the exception: they run in copies of their own beside the ticks. Once worlds tick on the workers ([#1653](https://github.com/orewyn/orewyn/issues/1653)), they call plugins for claimed blocks in turn, in the order of the worlds ([ADR-3991](../adr/ADR-3991-worlds-call-their-plugins-in-turn.md)).

Tick phases. A barrier separates each phase: prepare (on the tick thread: positions, active sections), decide, apply (on the tick thread) and react. A phase posts all its calls and then waits for the answers. Each call reads the snapshot of its phase. A write or a raised event leaves the plugin when the handler makes it ([ADR-1989](../adr/ADR-1989-plugins-send-changes-when-made.md)), and the writes of a phase are applied after it, in plugin-ID order, so a phase gives the same result on one thread and on many. A replay recorded with one `tick.workers` or `plugins.threads` plays back with any other. A replay and the test harness run plugins in step: the tick waits for every call, however long it takes.

### Active sections

The kernel simulates the active sections of each world. A plugin does not see them.

- A section is 8 × 8 chunks.
- A player keeps the sections of its footprint active: the chunks within `regions.simulation-distance-chunks` (default 10; [ADR-0422](../adr/ADR-0422-settings-of-the-worlds.md)). A loaded redstone circuit that reaches into a footprint keeps its other sections active too ([ADR-0281](../adr/ADR-0281-circuit-sections-are-active.md)).
- The kernel does not group them into regions ([ADR-0572](../adr/ADR-0572-the-kernel-keeps-active-sections-not-regions.md)).

## IDs

- Format: `namespace:name`. A name can nest with `/`.
- A parent ID groups its children. Disable a parent to disable all its children. A child setting overrides its parent.
- IDs namespace all plugin content: commands, registry entries, permissions, saved data, channels.
- A package adds entries to the registries of the client, such as enchantments and damage types, as data that is read at the start; a change needs a restart ([Registry entries](#registry-entries), [ADR-2615](../adr/ADR-2615-plugins-add-registry-entries-as-data.md)).
- A world takes its mobs from the engine contract `orewyn:mobs/api`, as it takes its generator ([ADR-0593](../adr/ADR-0593-a-plugin-runs-the-mobs-of-a-world.md)). The provider also gives the spawn lists ([ADR-0664](../adr/ADR-0664-the-provider-of-mobs-lists-what-spawns.md)).
- One file can supply many plugins. Admins do not see files.

```toml
[plugins]
"acme:arena" = true
"acme:arena/lobby" = false
"vanilla:redstone" = true
```

## Manifest

```toml
id      = "acme:shop"
version = "1.4.0"
roles   = ["game"]

[requires]
"acme:economy/api" = "^2.1"

[optional]
"acme:discord/notify" = "^1"

[provides]
"acme:shop/api" = "1.4"

[permissions]
network          = false
cluster-services = ["acme:bank/api"]
```

- roles: game, proxy, service, or more than one. They decide where the plugin loads ([ADR-0295](../adr/ADR-0295-plugins-on-a-proxy.md)). Proxy plugins do routing and login checks; chat across the cluster needs none of them ([ADR-0473](../adr/ADR-0473-chat-goes-through-the-service-instance.md)). The role `service` is for a plugin that provides a cluster-scope contract ([ADR-0455](../adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)).
- permissions: the admin approves each one at install. A plugin with a permission that is not approved stays off, and the start prints the lines that approve it. For local test builds, `plugins.approve-all-permissions = true` approves them all; it is off by default ([ADR-0307](../adr/ADR-0307-approve-plugin-permissions-one-by-one.md)).
- A plugin repository and signing come after the stable release.

## Registry entries

A package may hold the `orewyn:data` section beside the manifest: one JSON object that maps each path of a data pack, such as `data/acme/enchantment/zap.json`, to the file's content. It holds entries and tags of the registries of [ADR-2615](../adr/ADR-2615-plugins-add-registry-entries-as-data.md). A native plugin returns the same files.

The instance reads the section of each plugin that may start before it reads the registries, and checks it with the loader of the data packs (`orewyn-registry`). A plugin with a wrong file is left out, with its dependents, and the registries are built again without it. A reload is measured against the files of the start: any difference refuses the set. `cargo orewyn build` writes the section from the crate's `data` folder and runs the same checks.

A game instance sends the added entries to each proxy, one message for each registry, before the view of its worlds (link version 21). It ends a link of an older version while it has any.

## Plugin folders

`orewyn.toml` holds the basic configuration of a plugin. The rest is in the plugin's folder, `<plugins.dir>/<namespace>.<name>/`. A plugin registers its default files in its manifest:

```toml
[plugin.files]
"config.toml" = """
max-speed = 0.7
"""
"kits/starter.toml" = """
name = "starter"
"""
```

The instance writes the files that are missing and gives the plugin the folder through `host:settings/read`. The settings file is `config.toml`, `config.json`, `config.yml` or `config.yaml`, never more than one, and a default is not written where the admin has another ([ADR-2814](../adr/ADR-2814-plugin-settings-can-be-json.md), [ADR-2816](../adr/ADR-2816-plugin-settings-can-be-yaml.md)). Plugins still open no files: the host reads them ([ADR-0219](../adr/ADR-0219-a-folder-for-each-plugin.md)).

## Dependencies and communication

Plugins depend on contracts, not on other plugins. Plugins communicate through three channels. All calls go through the host.

| Channel | Use it for | Coupling | Example |
|---|---|---|---|
| Contract call | "Do this for me" | Declared dependency | acme:economy/api transfer |
| Event | "This happened" | None. No subscriber means no effect. | acme:bedwars/bed-destroyed |
| Shared component | State that other plugins read often | Declared read access | acme:economy/wallet on each player |

Dependencies:

- A contract has the namespace of the plugin that defines it. Any plugin can implement it.
- A contract of Orewyn keeps its version when it changes, until the [API freeze](../milestones/api-freeze.md). Until then, a package is supported only on the build of Orewyn that it was built with. After the freeze, each change raises the version, and a contract breaks only in a new major version of Orewyn ([ADR-3593](../adr/ADR-3593-a-contract-keeps-its-version-until-the-api-freeze.md)). The author of a plugin-defined contract chooses its version.
- The contract author sets the contract as exclusive (one provider) or shared (all providers).
- The host resolves the dependency graph at start and at each reload. A missing contract, a version conflict or a cycle stops the load with an error.
- The graph has no cycles. Thus two plugins cannot wait on each other.
- Plugins start side by side. Those that can reach a common plugin through contracts, or that use the database, start one after another, in plugin-ID order, and what they log comes out in that order ([ADR-3239](../adr/ADR-3239-plugins-start-side-by-side.md)). Each logs how long its start took. The plugins of one package share the linking of its imports: each manifest is checked against them, and they are linked once ([ADR-3965](../adr/ADR-3965-a-package-is-linked-once.md)).
- Disable a provider: hard dependents disable. Optional dependents see "unavailable".
- A reload keeps dependents if the contract version matches. A major version change needs compatible dependents first.

## Contract calls

```wit
package acme:economy@2.1.0;

interface api {
  use host:types/player.{player};
  balance: func(p: borrow<player>) -> result<u64, error>;
  transfer: func(from: borrow<player>, to: borrow<player>,
                 amount: u64) -> result<_, error>;
}
```

- Each function returns a result. If the provider fails, the caller gets an error. The instance continues.
- Arguments use typed handles, not raw IDs. The host checks that each handle is valid.
- Calls within an instance are synchronous. Cluster-scope calls resolve at the next tick by default. A call marked immediate does not wait for the tick: on one instance, it runs when the callee copy is free; across instances, it is sent at once and its result returns as an event. Replay records the results of immediate calls, because their timing is not deterministic.
- The provider of a cluster-scope contract runs once for the cluster, on the service instance. A game plugin lists the contract in `permissions.cluster-services` and calls it through `host:cluster/services`; the answer arrives in a later tick. The arguments are plain values, not handles, and a call without a link fails ([ADR-0455](../adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)).
- A plugin handles one call at a time. A call cannot enter a plugin that is in a call. Use events for callbacks.
- A plugin can call only the contracts in its manifest.

## Shared components

- The defining plugin writes the component. Other plugins read it, or get a write grant from the admin.
- The host stores, saves and migrates components. Components move with their entity between shards.
- Components are the fastest channel. The host copies them in bulk, once for each plugin in each tick (see [data model](data-model.md)).

## Plugin time limits

- Each plugin call has a soft deadline and a hang deadline. Defaults: soft 5 ms, hang 10 s. The host uses Wasmtime epoch interruption, with a 1 ms epoch that stands still between calls.
- A call in step also has the hard deadline, 20 ms by default and less than half a tick (25 ms): decide, the apply hook of a plugin's own event, a command inside a command, a use of a claimed block and a station question. The tick waits that long for it, the time in the inbox included. Then the call counts as timed out. Until the handler that was in the way ends, further calls in step to that lane time out at once. The handler goes on: nothing traps, and the plugin is not paused. What it sets in a claimed block afterwards is refused. Every other call is waited for however long it takes.
- A plugin can ask in `[plugin.limits]` for a higher hard deadline (up to 1000 ms) and more memory (up to 4096 MiB). It gets them only when the config sets `raise-limits` for it, which is off by default ([ADR-0233](../adr/ADR-0233-plugins-ask-for-higher-call-limits.md)). The half-tick bound applies to the instance-wide key only. The hang deadline of such a plugin is at least its hard deadline.
- No tick waits for `generate` of `orewyn:world-gen/api`, so it has the deadline of a job, `plugin-limits.job-deadline-ms`, unless the plugin has state hooks ([ADR-0550](../adr/ADR-0550-chunks-are-made-beside-the-ticks.md)).
- At the soft deadline, the host records an overrun. The call continues.
- At the hang deadline, the call traps. A trap ends the plugin copy, and its memory is lost.
- After a trap, the host makes a new copy from host components. It calls the restore hook with the last saved state.
- The timeout result of the field applies to the decision of that call.
- `traps-before-pause` traps within a minute pause the plugin and alert the admin: 1 second, doubling to 30 seconds for each further trap. The paused plugin keeps what it made, and its events wait. A critical plugin only raises the alert.
- A plugin that sets `hold = true` on its `orewyn:player/chat` subscription is not paused either. A chat line that it did not answer about waits, with every later line, and is tried again each second. The queue takes 256 lines, and the oldest line is given up after 30 tries; its sender is told ([ADR-3216](../adr/ADR-3216-chat-waits-for-a-plugin-that-holds-it.md)).
- A plugin that sets `closed = true` on a subscription makes a required check: what it gave no valid answer about is cancelled, and the plugin is critical, whatever worlds are loaded. The start stops when it is on and does not load ([ADR-3521](../adr/ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)). `#[orewyn::moderate]` of the SDK makes one of each event with typed text ([ADR-3526](../adr/ADR-3526-one-handler-moderates-every-typed-text.md)).
- A plugin is critical while a loaded world uses a behaviour that it provides: the generator of a world, or a claim on blocks or stations while a world is loaded. A plugin that a critical one requires is critical too. Nothing turns it off while the instance runs: each failure ends one copy, a new copy that does not start is tried again after 1 second, doubling to 1 minute, and a changed toggle or a removed package applies at the next start. A chunk step that failed is tried again the same way ([ADR-0592](../adr/ADR-0592-a-critical-plugin-is-never-stopped.md)).

## Hot reload

Built in the [hot reload milestone](../milestones/hot-reload.md) ([ADR-0061](../adr/ADR-0061-the-reload-trigger-and-reload-sets.md) to [ADR-0067](../adr/ADR-0067-reload-in-replay.md)). The host holds state and plugins hold code. A reload occurs between ticks.

1. A watcher thread polls the plugin folder and the config file every `poll-ms` and closes a reload set after `debounce-ms` without a new change.
2. The watcher reads the new manifests and checks the whole set against the plugins that run: the dependency graph, contract versions, permissions, event fields, conflicts, component versions and migrations. A failure refuses the whole set, logs why and changes nothing. The same files are not tried again until one changes.
3. The watcher compiles the new packages at the same time through the compilation cache ([ADR-2995](../adr/ADR-2995-packages-compile-at-the-same-time.md)) and links them.
4. At the start of the next tick the kernel saves each old copy (`orewyn:lifecycle/state.save`), migrates components on copies of the columns, and restores the state into each new copy (`restore`). A copy that did not start, a hook that traps, errors or hits the hang deadline, a state over `state-max-mib`, or a total over `budget-ms` rolls everything back: the old copies and the old components stay live.
5. On success the new copies, manifests and columns go live together. The next tick uses the new code.

The watcher builds no new set until the kernel answers the last one, so each set is compared against the plugins that run ([ADR-0635](../adr/ADR-0635-the-watcher-waits-for-the-kernel-s-answer.md)).

- A plugin that exports the state hooks keeps its memory state: `save` returns it as one list of bytes, and `restore` gets the same bytes and the version that saved them ([ADR-0574](../adr/ADR-0574-the-state-of-a-plugin-is-one-piece.md)). One that does not starts again with empty memory, and the log says so.
- Every `save-interval-ticks` ticks the kernel saves each copy that has a save hook. A copy that traps restarts from its last save instead of empty ([ADR-0062](../adr/ADR-0062-periodic-saves-for-trap-recovery.md)).
- No tick waits for a periodic save. The plugins take turns within the interval, a save runs after what is in the plugin's inbox, and a plugin whose last save still runs is not asked again ([ADR-3793](../adr/ADR-3793-no-tick-waits-for-a-periodic-save.md)). In step with the tick (a replay, the test harness), all save in one tick, which waits for them.
- Components carry over with no plugin code.
- Component schemas have versions. A new layout needs a higher version and a migration; a reader declares the version it reads ([ADR-0063](../adr/ADR-0063-component-versions-and-the-reader-rule.md), [ADR-0064](../adr/ADR-0064-migrations-on-column-copies.md)).
- The host refuses a reload that breaks a contract that dependents use. A minor or patch change keeps dependents linked.
- Native plugins update only with a restart; a toggle of one applies at the next start and the log says so. A toggle or a removed package of a critical plugin waits for the next start too; new code of it still reloads.
- A reload set is an input of the replay: the tick that applied it records the package bytes and the config text ([ADR-0067](../adr/ADR-0067-reload-in-replay.md)).
- One serialisation system does three tasks: save, shard migration and hot reload. The hot reload milestone builds it for save and hot reload.
- Known limits: the pause grows with the size of the state (see [performance](performance.md)); a pause ends early only with a reload of new code for the plugin, or when it becomes critical.

## Contract code generator

Wasmtime `bindgen!` makes host traits for imports and wrappers for exports. It does not make a trait that a native crate can implement as a provider. Thus the platform has its own generator.

- Input: WIT files, parsed with the wit-parser crate.
- Output for each contract: one Rust trait, an adapter for native providers, a typed proxy for WebAssembly providers, and guest bindings for the SDKs.
- The contract registry holds `Arc<dyn Trait>`. A caller does not know if a provider is native or WebAssembly.
- Plugins do not export resources to other plugins. Only the host owns resources, so handles stay valid after a reload.

## SDKs

- Rust SDK: a preview exists (`orewyn-sdk`, `cargo orewyn`, examples; [guides](../guides/sdk/getting-started.md)). It wraps the generated guest bindings with typed events, queries and contracts, and macros that check the code against `orewyn.toml` at compile time. Its API is not frozen before the [API freeze](../milestones/api-freeze.md) ([ADR-0074](../adr/ADR-0074-the-sdk-is-a-preview.md)).
- Java SDK: in the stable release if the Java to WebAssembly component toolchain is ready (WasmGC output for WASI and the component model). If not, after it. The Java plugin converter uses the same toolchain later.
- The contract generator (`orewyn::tools::witgen`) makes the contract code, and the bindings of plugins that define their own contracts; `wit_bindgen::generate!` makes the bindings of the platform's worlds ([ADR-2599](../adr/ADR-2599-generated-contract-code-is-built.md)) ([ADR-0026](../adr/ADR-0026-contract-generator-output.md), [ADR-0071](../adr/ADR-0071-plugin-defined-contracts-and-where-bindings-go.md)). The host registers a contract that no built-in plugin knows ([ADR-0075](../adr/ADR-0075-dynamic-contracts-in-the-host.md)).

## Java plugin conversion (after the stable release)

An SDK tool converts Bukkit and Paper plugins into WebAssembly plugins. The runtime has no compatibility layer. It sees only normal plugins.

1. Analyse the plugin jar and its bundled libraries. Write a report: converts, needs a fix, cannot convert.
2. Link the plugin with a Bukkit shim library. The shim uses the Java bindings of the platform API.
3. Compile ahead of time to WebAssembly with WasmGC.
4. Wrap the output as a component.

| Plugin feature | Result |
|---|---|
| Event listeners, commands, config, inventories, permissions | Converts |
| Scheduled tasks | Converts. Delayed and repeating tasks become host timers (`host:schedule/timers`, [ADR-0354](../adr/ADR-0354-plugin-timers.md)). Async calculations become jobs (`host:jobs/run`, [ADR-0355](../adr/ADR-0355-jobs-run-plugin-code-beside-the-tick.md)); async input and output become host calls that answer later. |
| JDBC | Converts. Calls go to a host database service. |
| Background threads | Needs a fix |
| Heavy reflection | Needs a fix |
| NMS, CraftBukkit internals, ProtocolLib packet hooks | Cannot convert |

Toolchain status:

- Wasmtime 47 enables Wasm GC and exceptions by default (Bytecode Alliance, 2026-07-20).
- GraalVM has a WebAssembly backend that uses WasmGC. It targets browsers and JavaScript hosts. Threads and networking are not supported yet (The New Stack, 2025-04-22).
- Output for WASI and the component model is a gap. Build it or wait for it.

Each converted plugin gets a memory quota, because it carries Java runtime code.

A generator plugin is asked with its world's settings, and its calls run on spare copies with the deadline of a job ([ADR-0584](../adr/ADR-0584-plugin-generators-get-their-world-and-time.md)).
