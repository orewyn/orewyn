# Plugins: install, toggle, approve, limit

This guide is for admins and for people who write plugins. It describes plugins, hot reload and the test plugins. The design is in [plugins](../design/plugins.md).

## Install a plugin

1. Put the package, a `.wasm` file, in the plugin folder. The default folder is `plugins` next to `orewyn.toml`. Set `plugins.dir` to change it. A missing folder holds no plugins.
2. Start the instance. It reads the manifest inside each package, logs each plugin that starts, and logs why a plugin does not.

One package can supply many plugins. You do not see files in the config, only plugin IDs.

## Turn plugins on and off

Each plugin ID is a key under `[plugins]` in `orewyn.toml`. A plugin that has no setting is on. A plugin with no setting follows its nearest parent that has one, and a setting on the plugin itself wins.

```toml
[plugins]
dir = "plugins"
"vanilla:mobs" = false          # turns off vanilla:mobs and all its children
"vanilla:mobs/phantom" = true   # except this child
```

## Turn off parts of vanilla survival

Orewyn still holds most of vanilla survival itself. Each part has an ID under `[plugins]`, so an instance that needs none of it, such as one for a minigame, turns it off. All are on by default ([ADR-0555](../adr/ADR-0555-each-part-of-survival-has-a-switch.md)).

```toml
[plugins]
"vanilla:hunger" = false
"vanilla:daylight" = false
```

| ID | What `false` stops |
|---|---|
| `vanilla:mobs` | What mobs do; natural spawning, the animals of new chunks and phantoms. `/summon`, spawn eggs and the spawn rules of plugins still work. `vanilla:mobs/<name>` stops only what that mob does. |
| `vanilla:redstone` | Circuits, pistons, hoppers and dispensers. |
| `vanilla:growth` | Plants and grass growing and spreading, leaf decay, farmland drying, ice and snow forming and melting, dripstone, coral dying, eggs hatching. A plant still breaks when its support goes. |
| `vanilla:copper` | Copper ageing. An axe and wax still work. |
| `vanilla:hunger` | Exhaustion, starving, the healing from food and on peaceful, and the food and saturation of eating and of the saturation effect. A food that can be eaten is still used up with its effects, and plugins still hear [`orewyn:player/exertion`](sdk/events.md) and set the food. |
| `vanilla:daylight` | The day cycle and weather that changes by itself. `/time`, `/weather`, plugins and the game rules still set the values. |
| `vanilla:sleep` | Beds, which then do nothing and set no respawn point, and the night that sleepers skip. A plugin still [puts players to bed and sets respawn points](sdk/events.md#sleep-and-respawn-points). |
| `vanilla:advancements` | Vanilla's advancements. Those of plugins stay, and plugins may then [add under `minecraft:`](sdk/events.md#advancements). |
| `vanilla:statistics` | Counting vanilla's statistics. Plugins still change statistics. |
| `vanilla:recipe-book` | Recipes that unlock by crafting or by a vanilla advancement. `/recipe` and plugins still unlock them. |
| `vanilla:portals` | Lighting a Nether portal, filling an end portal frame, and portal travel. Death and `/execute in` also stop following the links between worlds. Plugins still hear [`orewyn:player/portal`](sdk/events.md#portal-travel) with the linked world, and can run the travel. |
| `vanilla:loot` | The loot of containers of structures. The chest keeps its table, and fills once the part is on again. A plugin that [claims the loot](sdk/blocks.md#containers-with-a-loot-table) of a container still fills it. What a broken block or a killed mob drops stays. |
| `vanilla:fishing` | Fish that bite. A rod still casts and pulls entities. A plugin can [run fishing](sdk/events.md#run-fishing). |
| `vanilla:hives` | Bees going into hives and coming out by themselves, and shears and bottles taking the honey of a full hive. A broken hive still lets its bees out. A plugin can [run hives](sdk/data.md#beehives). |
| `vanilla:commands` | Every built-in command but `help`, `list`, `stop`, `op`, `deop`, `kick`, the bans, the whitelist, `save-*`, `backup`, `pregenerate`, `profiler`, `instance`, `transfer` and `setidletimeout`; also functions. Commands of plugins stay. |
| `vanilla:trading` | The trade of villagers: a use of one neither draws offers nor opens a screen. A plugin can [trade with them](sdk/events.md#trade-screen). |

These are read at start: a change needs a restart.

## Approve permissions

A plugin lists the permissions it needs in its manifest. It does not start until the config approves every one of them. For each plugin that stays off, a start (also a reload, and `orewyn --check-plugins`) prints on standard error the lines that approve it:

```toml
# Add to orewyn.toml to approve acme:warp; if the table is there, set `approved` in its permissions.
[plugins."acme:warp"]
permissions.approved = ["host:players/read"]
```

Read the list, then add the lines to `orewyn.toml`. `plugins.approve-all-permissions = true` approves everything that every plugin asks for; use it only for your own local test builds. It is off by default ([ADR-0307](../adr/ADR-0307-approve-plugin-permissions-one-by-one.md)) and the server logs a warning at start when it is on.

TOML cannot hold `"a:b" = true` and a table `[plugins."a:b".permissions]` together ([ADR-0025](../adr/ADR-0025-plugin-config-tables.md)). To approve permissions, write the plugin key as a table:

```toml
[plugins."namespace:name"]
enabled = true
permissions = { approved = ["host:players/read"] }
```

Permissions:

| Permission | Allows |
|---|---|
| `host:database/use` | Using the shared database ([database guide](database.md)). The plugin's SQL can read and write the tables of other plugins. |
| `host:http/serve` | Answering the HTTP requests for the plugin's own path ([Serve HTTP](#serve-http)). |
| `host:http/send` | Sending HTTP requests to the hosts that the config lists ([Send HTTP](#send-http)). |
| `host:instance/read` | Reading facts about the instance: offline mode, versions, tick time, player limit, instance name and the plugins that run with their versions, and whether the saving between ticks is on. |
| `host:instance/manage` | Setting the ticks of the instance: rate, freeze, step and sprint. A frozen or sprinting instance affects every player. |
| `host:instance/operate` | Stopping the instance, saving it, turning the saving between ticks off and on, and setting the idle timeout. A plugin with it can take the instance down for everyone. |
| `host:instance/backups` | Starting a backup, and reading how backups ended and their names. |
| `host:instance/pregeneration` | Starting, pausing, resuming and cancelling pre-generation runs, which take CPU and disk. |
| `host:instance/profiler` | Starting and stopping the profiler, and reading what each plugin costs. |
| `host:old-chunks/read` | Reading the chunks of an older version, for a generator that blends with them. |
| `host:registry/read` | Reading properties of blocks and items, names and climates of biomes, and tags of blocks, items, fluids, biomes, enchantments and entity types. |
| `host:registry/write` | Adding enchantments, biomes and other registry entries from the package ([Add registry entries](sdk/data.md#add-registry-entries)). A bad entry can keep every client out. |
| `host:cache/use` | Sharing values between the copies of the plugin ([generators](sdk/generators.md#share-values-between-the-copies)). |
| `host:vanilla-data/read` | Reading the files of the extracted vanilla data ([Vanilla data](sdk/data.md#vanilla-data)). |
| `host:data-packs/read` | Reading the files of the data packs of the default world ([Data packs](sdk/data.md#data-packs)). |
| `host:log/write` | Writing lines to the instance log. A component that imports the log needs it. The message of a line is cut at 4 KiB, and a plugin writes at most 1,000 lines of each level in 10 seconds. |
| `host:players/read` | Reading `host:player/profile` and `host:player/connection` in a query, and listing who is online with `host:players/read`. |
| `host:components/write:<component>` | Writing a component that the plugin does not define. |

## Serve HTTP

A plugin with the permission `host:http/serve` answers HTTP requests. The instance listens; the plugin opens no socket. Turn the listener on in `orewyn.toml`:

```toml
[http]
enabled = true
# bind = "127.0.0.1"
# port = 8765
# max-connections-per-address = 16
```

The listener takes 64 connections at once, at most 16 from one address (an IPv6 `/64` is one address). It closes a connection over either limit. A reverse proxy has one address for all its clients: behind one, set `max-connections-per-address = 64` and limit each client in the proxy.

The plugin `acme:shop` gets every request under `http://127.0.0.1:8765/acme/shop/`, with the path below that prefix. The SDK side is in [Data](sdk/data.md#serve-http).

The instance checks no password and has no TLS. The plugin checks its callers. To reach it from another machine, use a reverse proxy that sends `Host: 127.0.0.1` (nginx does by default), or set `bind`.

A request body is at most 1 MiB and a response body 8 MiB. A plugin has at most 32 requests open; the next gets 503. A request with no response after 30 seconds gets 504.

## Send HTTP

A plugin with the permission `host:http/send` sends requests, such as to a webhook or a vote list. It reaches only the hosts that you list for it in `orewyn.toml`, also when `approve-all-permissions` is on:

```toml
[plugins."acme:shop"]
permissions = { approved = ["host:http/send"], hosts = ["discord.com"], private-hosts = ["127.0.0.1:9000"] }
```

An entry is a host, for port 80 of `http` and 443 of `https`, or `host:port`. A host in `hosts` is reached at public addresses only. Use `private-hosts` for a service on this machine or in your network. A redirect is followed only to a listed host.

A request body and an answer body are at most 1 MiB, a plugin has at most 8 requests open, and a request has 10 seconds. A restart applies a change. The proxy settings of the environment are not used. The SDK side is in [Data](sdk/data.md#send-http).

## Plugin folders

`orewyn.toml` holds what the instance needs to know about a plugin: whether it is on, its permissions, band and database tables. Everything else is in the plugin's own folder next to the packages, named after its ID with `.` for `:` and `/`:

```
plugins/
  greeter.wasm
  acme.greeter/
    config.toml
  acme.guard.fly/
    config.toml
    kits/starter.toml
```

The instance creates the folder of each plugin that runs and writes the default files that the plugin ships, when they are not there. It never overwrites a file. A file you add yourself is read too, so a plugin can take any number of files.

`config.toml`, `config.json`, `config.yml` or `config.yaml` holds the plugin's settings. This is TOML:

```toml
max-speed = 0.7
alerts = true
exempt-worlds = ["orewyn:lobby", "orewyn:arena"]
```

The same settings in `config.json`:

```json
{
  "max-speed": 0.7,
  "alerts": true,
  "exempt-worlds": ["orewyn:lobby", "orewyn:arena"]
}
```

The same settings in `config.yml`:

```yaml
max-speed: 0.7
alerts: true
exempt-worlds: ["orewyn:lobby", "orewyn:arena"]
```

A folder has one of the four. With more than one, the instance does not start, and names them. To use the other format than the one that a plugin ships, write your file and delete the default; the instance does not write the default again.

In JSON, the file is an object, `null` means that a key is not set, a key that is there twice is refused, and objects and arrays nest at most 64 deep. A plugin reads any other `.json` file of its folder the same way ([ADR-2814](../adr/ADR-2814-plugin-settings-can-be-json.md)).

YAML is read as YAML 1.2, and a plugin reads any other `.yml` or `.yaml` file of its folder the same way ([ADR-2816](../adr/ADR-2816-plugin-settings-can-be-yaml.md)). The file is a table, and an empty file is an empty one. `null`, `~` and no value mean that a key is not set. Dates, `12:30` and `1_000` are text. A file from another server can use what Orewyn refuses, by its line:

| In the file | Write instead |
|---|---|
| `yes`, `no`, `on`, `off` as a value | `true` or `false`, or quotes for text |
| A whole number with a leading zero, such as `010` | The number without the zero, or quotes for text |
| Anchors `&a`, aliases `*a`, `<<` | The values themselves |
| Tags such as `!!str` | Quotes for text |
| A second document after `---` | One document for each file |

A key that is there twice, a key that is a list or a table, an empty key, a whole number over 64 bits and more than 100 lists and tables inside one another are refused too.

Values are read as text; a list arrives as `orewyn:lobby,orewyn:arena`. A plugin reads nested tables and lists as a tree, with the line of each value, so its messages can point into your file. A plugin also reads the settings of its parent IDs for keys it does not set (`acme:guard/fly` reads `acme.guard/config.toml`). A plugin reads only these, through the permission `host:settings/read` ([ADR-0219](../adr/ADR-0219-a-folder-for-each-plugin.md)).

Limits: 64 files and 8 MiB for each folder, paths of up to four parts made of letters, digits, `.`, `_` and `-`. Symbolic links and other names are skipped with a warning.

The instance reads the folders again every second. A change reaches the plugin without a restart; a settings file that does not parse, or a second one, is logged and the plugin keeps what it had. A plugin with `host:settings/write` can add keys that are not there, such as those of a new version, to whichever of the formats you write, and never changes or removes yours, comments and order included ([ADR-0373](../adr/ADR-0373-nested-settings-and-changes.md), [ADR-2817](../adr/ADR-2817-plugins-add-keys-to-json-and-yaml.md)). In a YAML file the plugin's comment goes above the key. JSON has no comments, so the comment is left out there.

## Limits

```toml
[plugin-limits]
soft-deadline-ms = 5        # a call over this is logged
hard-deadline-ms = 20       # the longest that a tick waits for a decision (must be under 25)
hang-deadline-ms = 10000    # a call over this traps (at most 60000)
job-deadline-ms = 10000     # a job beside the tick over this is stopped (at most 60000)
memory-mib = 64             # for each plugin copy
traps-before-pause = 3      # so many traps within a minute pause the plugin, unless a world uses it
```

These are the limits of every plugin. A plugin that needs more says so in its manifest, and gets it only when you allow it for that plugin ([ADR-0233](../adr/ADR-0233-plugins-ask-for-higher-call-limits.md)):

```toml
[plugins."namespace:name"]
raise-limits = true    # off by default; approve-all-permissions does not turn it on
```

Without it the plugin runs with the limits above, and the log says what it asked for. Allow it only for plugins that you trust: a call usually holds the tick, so a call over 50 ms makes the tick late for every player. The key applies to that exact plugin ID, not its children. The log names each plugin that has raised limits.

A trap costs one status answer: the edge answers with the other plugins' values or the defaults. A player who has joined stays connected. After a trap the plugin gets a new copy, so it loses its memory. A plugin that keeps trapping is paused.

## Compile plugins before a start

The first start after an install or an upgrade compiles every package, and nobody can play until it ends. Compile them before:

```sh
orewyn compile --config orewyn.toml
```

The command compiles every package of `plugins.dir` into `plugins.cache-dir` and ends. It starts no world and runs nothing of a plugin. It fails when a package does not compile or the cache cannot be written. Run it while the old instance still runs, or while you build a container image:

```dockerfile
USER orewyn
WORKDIR /srv/orewyn
COPY --chown=orewyn orewyn.toml ./
COPY --chown=orewyn plugins/ plugins/
RUN orewyn compile
```

Run it as the user of the instance: the instance does not use a cache directory that another user owns, or that other users can write to. An entry works on another machine with the same kind of processor. These changes make it unusable, and the next start compiles again:

- another version of Orewyn, with another version of Wasmtime
- a processor with other features, or another operating system
- a changed package


The third trap within a minute (`traps-before-pause`) pauses the plugin for 1 second. Each further trap doubles the pause, up to 30 seconds. After 10 minutes without a trap, or a reload of the plugin, the count starts again. Each pause logs an error with the target `orewyn::alert`, and the status shows the plugin as paused and for how long ([ADR-0663](../adr/ADR-0663-a-plugin-that-keeps-trapping-is-paused.md)).

During a pause:

- The plugin keeps what it made: entities, NPCs, timers, chunk tickets, placeholders and commands.
- It is not called. The events that it reacts to and its messages wait for it, at most 1024 of each.
- It decides nothing, as if it were off. **A protection plugin protects nothing until the pause ends.**
- A call to one of its contracts answers that the contract is unavailable. Plugins that require it stay on.

The instance never turns a plugin off by itself. To turn it off, use its toggle under `[plugins]`.

## Plugins that a world uses

A plugin is critical while a world uses it:

- a world names it as its `generator`;
- it claims blocks or stations (`[blocks]`);
- it makes a required check: `closed = true` on an event, as a moderation plugin has;
- a critical plugin requires it.

The instance never pauses a critical plugin, and a plugin that becomes critical during a pause runs again at once.

| What happens | What the instance does |
|---|---|
| The plugin traps | Starts a new copy. If the copy does not start, tries again after 1 second, then twice as long each time, up to 1 minute. |
| It traps `traps-before-pause` times in 10 minutes | Logs an `orewyn::alert` error. The plugin stays on. |
| A required check gives no valid answer | Cancels what it was asked about, tells the player, and logs one `orewyn::alert` error. Your console commands still run. |
| A chunk step fails | Tries the chunk again at once, then with the same waits. Other chunks go on. The third failure in a row logs an alert with the plugin, the world and the chunk. |
| A pregeneration reaches such a chunk | Goes on, and names at its end the chunks that it did not make. |
| You turn it off or remove its package | Logs a warning. The change applies at the next start. |
| You replace its package | Reloads it. The old code answers until the new code is ready. |

## Permission plugins

A plugin with `host:permissions/write` decides what players may do, so a failure of it never gives anyone more ([ADR-3531](../adr/ADR-3531-a-player-waits-for-the-permission-plugin.md)):

| What happens | What the instance does |
|---|---|
| A player joins | The player runs no command, and `has-permission` says no, until each such plugin has set their permissions. |
| The plugin traps, misses its deadline or says nothing | Players who are online keep what was last set. Those who wait are asked for again after 1 second, then twice as long each time, up to 1 minute. After 5 seconds the instance logs an `orewyn::alert` error that names the plugin. |
| It keeps trapping | It is never paused. |
| You turn it off or remove its package, with a reload | What it said goes, and the operator levels decide again. |

The console and RCON work throughout.

## What startup refuses

The instance does not start, and names the plugins and the contract, when:

- a package has no valid manifest, or two packages supply one plugin ID;
- a plugin requires a contract that nobody provides, or only at another version;
- the dependency graph has a cycle;
- two plugins provide an exclusive contract;
- two plugins set the same field of an event, or two define the same component;
- two installed plugins define the same event, also when one is off (remove one of them);
- a plugin that a world needs (its generator, or a claim on blocks), or that makes a required check or sets permissions, is turned on but does not load, or lacks an approval.

Any other plugin that only fails to load (it imports something its manifest does not declare, or its code reads more than the manifest declares) is left out, with its hard dependents, and the instance starts without it.

## The plugins in this repository

The crates in `test/plugins/` are fixtures of the tests, not plugins to install.

## Build the test plugins

```sh
rustup target add wasm32-wasip2   # once; cargo xtask plugins checks and tells you if it is missing
cargo xtask plugins
```

The command builds the test plugins for `wasm32-wasip2` and writes packages to `test/plugins/target/packages/`, where the tests load them from. Run it again after `wit/` changes, such as after a pull: a host turns a plugin of an older contract off, so the tests refuse a package that is older than `wit/`. Two builds run at the same time: the second one compiles in `test/plugins/target/rest/` ([ADR-2830](../adr/ADR-2830-the-plugin-groups-build-in-two-lanes.md)).

## Write a plugin

Plugins are written with the [Rust SDK](sdk/getting-started.md) (preview): `cargo orewyn build`, `cargo orewyn test`. The examples in `test/plugins/` (`motd`, `greeting`, `engines`, `worm`) are written on it. Most test plugins in `test/plugins/*` use `orewyn_shared::guest` and a `manifest.toml` on purpose: they test the host at the level of the raw bindings (traps, deadlines, bad calls), which the SDK would hide. `cargo xtask plugins` adds the manifest of an `orewyn.toml` or `manifest.toml` to the package as the `orewyn:manifest` section ([ADR-0024](../adr/ADR-0024-manifest-in-a-custom-section.md)). It fails when a manifest does not ask for an import of the component: all the plugins of a package share one component, so each manifest must ask for all of its imports. Each raw build supports one world, chosen by a feature of `orewyn_shared::guest`; the entry point is `init(id)`, `start(context)` and `tick(input)`, in `wit/plugin.wit`.

## Worlds

A plugin is on for the whole instance or off. It gets the events, rows and calls of every world, temporary ones included, and its block claims hold in all of them. Events and rows say which world they are from. A plugin meant for some worlds [chooses them in its own code](sdk/scopes.md#choose-worlds-in-the-plugin).

The instance refuses `worlds` and `scope` in a plugin's table (`the plugin now runs once, so delete this key`). It also refuses the manifest table `[scaling]`. Delete them.

### Host contracts for worlds

| Contract | Permission | What it does |
|---|---|---|
| `host:worlds/read` | `host:worlds/read` | `all`, `default-world`, `lookup`, `id`, `kind`, `spawn`, `time`, `weather`, `difficulty`, `rule`, `border`, `player-count`, `world-of` |
| `host:worlds/manage` | `host:worlds/manage` | `create` a temporary world (empty or from a template), `reset` it, `unload` it, `move-player`, `move-player-to`, `keep-chunk` and `release-chunk` (at most 256 chunks for each plugin, [ADR-0368](../adr/ADR-0368-world-and-chunk-events.md)), `add-forced-chunk` and `remove-forced-chunk` (the chunks of `/forceload`, saved and without a limit, [ADR-0812](../adr/ADR-0812-plugins-force-load-chunks.md)), and set the [settings of a world](worlds.md#settings-of-a-world) |
| `host:saved-worlds/manage` | `host:saved-worlds/manage` | `create`, `load`, `copy` and `all`: worlds that outlast a restart ([worlds guide](worlds.md#saved-worlds)) |
| `host:saved-worlds/delete` | `host:saved-worlds/delete` | `delete-world`: delete a saved world and its files |
| `host:templates/write` | `host:templates/write` | `save-template`: write a copy of a template as a new template ([worlds guide](worlds.md#templates-and-copies)) |
| `host:storage/write` | `host:storage/write` | `save-world`, `set-stored-blocks` and `export-world` ([worlds guide](worlds.md#save-and-export-a-world-from-a-plugin)) |
| `host:players/read` | `host:players/read` | `online`: every player who is online with the handle, name, UUID, world, position and rotation, as the last tick left them, ordered by name; decide may call it |
| `host:players/message` | `host:players/message` | `send` a plain system message (not chat) to a player, for a plugin that calls the contract itself; `Ctx::tell` of the SDK needs `host:display/write` |
| `host:schedule/timers` | `host:schedule/timers` | Named [timers](sdk/events.md#timers), once or repeating; the host keeps them across a reload and a trap, not across a restart; at most 1024 pending for each plugin and world; decide cannot call it |
| `host:clients/read` | `host:clients/read` | `game-mode`, `abilities`, `client-info` (brand, registered channels (at most 128 identifiers of at most 128 bytes), client settings, the signed skin of the join), `operator-level` (1 to 4 from `ops.json`, 0 for none) `latency` (keep-alive round trip) and `stance` (sneaking, sprinting, swimming, gliding) of a player; decide may call them |
| `orewyn:player/container-click` | none | A click on a slot of the player's inventory (`window` 0) or of an open container (`block`). Cancel it and no item moves. To keep a container shut, cancel its `container-open` |
| `orewyn:player/container-open`, `container-craft`, `container-drag` | none | A container opens, a click takes what a grid or a station made (`item`, `count`, `all`), or a drag over slots ends. Cancel it and nothing opens or moves |
| `orewyn:player/container-close` | none | A container screen closed (`window`, `block`); react only |
| `orewyn:player/break-block` | none | A player is about to break a block. Cancel it and the block stays; `drops` and `experience` change what it gives |
| `orewyn:player/place-block` | none | A player is about to place a block. Cancel it and the block and the item stay as they were |
| `orewyn:player/use-bucket` | none | A player is about to fill or empty a bucket. Cancel it and the blocks and the bucket stay as they were |
| `orewyn:player/ignite` | none | A player is about to light a fire, a campfire, a candle or TNT. Cancel it and the blocks and the item stay as they were |
| `orewyn:player/leash-entity`, `unleash-entity` | none | A player is about to tie a lead to an entity or take it off. Cancel it and the leash stays as it was |
| `orewyn:player/shear-entity` | none | A player is about to shear an entity. Cancel it and nothing comes off; `drops` changes what does |
| `orewyn:player/fish` | none | A line is about to be cast, get a bite, lose it or be reeled in (`state`). Cancel it, or change the `catch` and the `experience` |
| `orewyn:player/shoot` | none | A player is about to shoot or throw. Cancel it and nothing leaves; `speed` changes how fast |
| `orewyn:world/projectile-hit` | none | A projectile is about to hit a block or an entity. Cancel it and the hit has no effects |
| `orewyn:player/edit-stand` | none | A player is about to put an item on an armour stand or item frame, take one or turn it, or to name a stand. Cancel it and both stay as they were |
| `orewyn:player/break-hanging`, `place-hanging` | none | A player is about to break a frame, painting or armour stand, or to hang a frame or painting. Cancel it and nothing changes |
| `orewyn:world/break-entity` | none | A frame, painting or armour stand is about to break, or a frame to lose its item, and no online player caused it; or an explosion is about to harm a boat, minecart or end crystal (`cause`, `loss`, `player`). Cancel it and it stays |
| `orewyn:player/drop-item` | none | A player is about to drop an item. Cancel it and the item stays where it was |
| `orewyn:player/pickup-item` | none | A player is about to pick up an item, an arrow or a trident. Cancel it and it stays where it is |
| `orewyn:player/consume-item` | none | A player has finished eating or drinking. Cancel it and the item and the food bar stay as they were |
| `orewyn:player/damage-item` | none | An item is about to lose durability, or with `breaks` to break. Cancel it and the item stays as it is |
| `orewyn:player/effect-change` | none | A player is about to get or lose a status effect (`action`). Cancel it and the effects stay as they are; `amplifier` and `duration` change what the player gets |
| `orewyn:player/toggle-sneak`, `toggle-sprint`, `jump`, `settings` | none | A player starts or stops sneaking or sprinting, jumps, or changes the client's settings; react only |
| `orewyn:player/push` | none | The server gives a player's own client a velocity, such as knockback, an explosion or a launch, before the moves that it explains; react only |
| `orewyn:player/toggle-glide`, `toggle-flight`, `swap-hands` | none | A player starts or stops gliding or flying, or trades the items of its hands. Cancel it and nothing changes; a landing cannot be cancelled |
| `orewyn:player/teleport`, `game-mode` | none | A player is about to be teleported or to get another game mode. Cancel it and nothing changes |
| `host:dialogs/write` | `host:dialogs/write` | `show` a dialog and `close` it; `show-named` shows one of a data pack or of vanilla by its ID ([Data packs](sdk/data.md#data-packs)). Every vanilla type: buttons of any number (`multi_action`), `notice`, `confirmation`, `dialog_list` and `server_links`; text and items in the body; inputs (text of one or several lines, checkbox, one of several options, slider); the settings external title, close with Escape, pause and after action. A button answers, which is the event `orewyn:player/dialog-answer` with the ID of the plugin and the value of each input, or does what the client does itself: open a web address (the client asks first), copy to the clipboard, suggest a command, run a command (as the player, with the player's permissions; the client shows a command that needs an operator level and asks before it runs), or show another dialog. The host takes an answer only to a dialog it showed, only values that fit, and once when the click closes the dialog. `open-book` opens a written book of 1 to 100 styled pages that the player does not get, and `open-sign-editor` opens a sign editor with four starting lines and no sign in the world; what the player leaves in it is the event `orewyn:player/sign-answer` |
| `host:resource-packs/write` | `host:resource-packs/write` | `offer` a resource pack (an `https` URL, its SHA-1, a prompt, whether it is required) and `remove` it; a plugin numbers its packs from 0 to 15. The client's answer is the event `orewyn:player/resource-pack`, and a player who declines a required pack is disconnected. The packs go when the plugin stops or the player leaves the instance |
| `host:menus/write` | `host:menus/write` | `open` a menu of 1 to 6 rows with a title and items (any component: name, lore, head, model data) or change the open one, `open-screen` the same on another vanilla screen (hopper, anvil and others), and `close` it. A click moves no item of the menu. `open-with-slots` marks slots that the player may fill and empty, `slot-items` reads what lies in them, and it goes back to the player when the menu closes ([ADR-0444](../adr/ADR-0444-open-menu-slots.md)). Clicks, the anvil's text field and closing are the events `orewyn:player/menu-click`, `orewyn:player/menu-text` and `orewyn:player/menu-closed`, with the ID of the plugin that opened the menu. `open-trades` shows the villager screen on a mob of the plugin with the plugin's offers, `open-trades-on` shows it on any entity by UUID, such as a villager of the world, and each trade is `orewyn:player/menu-trade` ([ADR-0724](../adr/ADR-0724-plugins-open-the-trade-screen-of-a-mob.md), [ADR-0741](../adr/ADR-0741-plugins-trade-with-any-entity.md)). `open-station` opens a working crafting table, stonecutter, cartography table, smithing table or ender chest with no block ([ADR-0443](../adr/ADR-0443-menu-screens-and-stations.md), [guide](sdk/events.md#menus-and-stations)) |
| `host:recipes/read` | `host:recipes/read` | `cooking`: what the recipes of the instance make of one item in a furnace, blast furnace, smoker or campfire, those of plugins included; decide may call it |
| `host:advancements/read` | `host:advancements/read` | `all`: every advancement that the instance awards, with its parent and criteria; decide may call it |
| `host:inventory/read` | `host:inventory/read` | `player` (slots 5 to 45: armour, main part, hotbar, off hand), `selected` (the held hotbar slot) and `container` (a chest, barrel, furnace or other container block in a loaded chunk, both halves of a double chest); decide may call them |
| `host:inventory/write` | `host:inventory/write` | `set` slots, `give` (what does not fit drops at the player's feet), `take` a count of an item, `clear`, `select` a hotbar slot, `set-container` and `clear-container`, at the end of the tick, at most 4096 calls and 4 MiB of components for each plugin and tick. A `set` leaves a slot alone that a player changed under it, so writing back what was just read never duplicates; contents kept over ticks overwrite, and a move between two places is not atomic ([ADR-0339](../adr/ADR-0339-plugins-change-inventories.md)) |
| `host:maps/write` | `host:maps/write` | `create` a blank map of a world at a scale and get its number, for the `minecraft:map_id` of a filled map, at most 64 in a tick ([maps](sdk/data.md#make-maps)); draw on a map and put cursors on it, for everyone or one player, at most 512 changes in a tick, and read what it shows ([drawing](sdk/data.md#draw-on-maps)); decide cannot call it |
| `host:tests/run` | `host:tests/run` | `run` a game test of a data pack at a test instance block, or the block that is there, and read how it ended; `reset`, `clear` and `stop`, at most 64 changes in a tick ([game tests](sdk/data.md#run-game-tests), [ADR-0822](../adr/ADR-0822-plugins-run-the-tests-of-data-packs.md)); decide cannot call it |
| `host:npcs/write` | `host:npcs/write` | `spawn` a player NPC in a world, or change the one with this number (name of 1 to 16 characters, place, signed skin, skin layers, sneaking), and `remove` it. `look` makes it any other kind of entity, with a size, a pose and the look of that kind ([NPCs of other kinds](sdk/data.md#npcs-of-other-kinds)). `hide`, `show`, `hide-from-all` and `show-to-all` decide who sees it ([ADR-0363](../adr/ADR-0363-plugins-hide-entities-from-viewers.md)); `outline`, `clear-outline`, `outline-for-all` and `clear-outline-for-all` give it a glowing outline ([outlines](sdk/data.md#outlines)). `equip` dresses it with packed items, `name-shown` hides or shows its name tag, `viewer-skin` shows each viewer their own skin on it, `animate` swings an arm or flashes it, and `turn` turns it for one viewer ([ADR-0376](../adr/ADR-0376-npcs-are-clicked-dressed-and-animated.md)). A hit or a use of it is the event `orewyn:player/attack` or `interact-entity` ([events](sdk/events.md#fights)). At most 256 for each plugin. It goes when its world unloads or its plugin is disabled. SDK: `ctx.spawn_npc` with `orewyn::npcs::Npc` ([guide](sdk/data.md#player-npcs)). |
| `host:entities/read` | `host:entities/read` | `entity` (type, position and rotation) and `component` of an entity that this plugin spawned, and `entities`, all of them in a world with their velocity, health and components, as the last tick left it; `placed`, the armour stands, frames, paintings, end crystals, carts and boats near a point, whoever placed them ([guide](sdk/data.md#placed-entities)); `items` and `carts`, the loose items and the minecarts with their velocity ([guide](sdk/data.md#loose-items-and-minecarts)); `mobs`, the living mobs near a point, whoever spawned them ([guide](sdk/data.md#mobs-near-a-point)); decide may call them |
| `host:entities/any` | `host:entities/any` | `teleport`, `turn`, `remove`, `kill`, `damage`, `push`, `add-effect`, `remove-effect`, `clear-effects`, `set-attribute`, `reset-attribute`, `add-attribute-modifier`, `remove-attribute-modifier`, `attribute`, `attribute-value`, `attribute-modifiers`, `equip`, `leash` and `unleash` on any player or entity, whoever spawned it, by the UUID that a selector gives, and reading its `eye-height` ([guide](sdk/data.md#any-entity)). |
| `host:nbt/read` | `host:nbt/read` | `get`: the NBT of any entity or online player, or of a command storage, by path ([guide](sdk/data.md#nbt-of-entities-players-and-storage)) |
| `host:nbt/write` | `host:nbt/write` | `merge`, `set` and `remove` at a path of the same, also of players ([ADR-0727](../adr/ADR-0727-plugins-read-and-change-data-as-nbt.md)) |
| `host:entities/write` | `host:entities/write` | `spawn` an entity of any vanilla type but `player` under a number of the plugin, `teleport` and `remove` it, `describe` how a display or interaction entity looks, `attach` and `detach` components that the plugin defines, `hide`, `show`, `hide-from-all` and `show-to-all` to decide who sees it, and `outline`, `clear-outline`, `outline-for-all` and `clear-outline-for-all` for a glowing outline ([outlines](sdk/data.md#outlines)). `turn-stand`, `dress-stand` and `set-frame` change placed armour stands and frames by UUID. At most 1024 for each plugin. It goes when its world unloads or its plugin is disabled, and is not saved. SDK: `ctx.spawn_entity` ([guide](sdk/data.md#entities-of-a-plugin)). `spawn-item`, `spawn-experience`, `spawn-projectile`, `spawn-minecart` and `spawn-minecart-from` make what the core runs and saves, and `take-item`, `move-item-into` and `push-cart` reach loose items and carts ([guide](sdk/data.md#tnt-items-projectiles-falling-blocks-and-minecarts)). |
| `host:data/read` | `host:data/read` | `world`, `chunk` and `block`: the values that plugins stored on a world, or on a loaded or fetched chunk and its blocks, `player`: those of a player by UUID, online or not, and `entity` and `any-entity`: those of an entity, named by its plugin and number or by its UUID, as the kernel last took them in, so a write shows from when the kernel takes it and not in the call that made it; decide may call them |
| `host:data/write` | `host:data/write` | `set-world`, `set-chunk`, `set-block`, `set-player` and `set-entity`: one key at the end of the tick, saved with its owner; the plugin's own keys, and others' only when shared. At most 32 KiB for a world, chunk, block, player or entity, 1 MiB for a chunk, and 4096 values and 4 MiB for each plugin and tick ([ADR-0424](../adr/ADR-0424-data-that-plugins-store.md), [ADR-0442](../adr/ADR-0442-data-that-plugins-store-on-players.md), [ADR-0447](../adr/ADR-0447-data-that-plugins-store-on-entities.md), [guide](sdk/data.md#values-on-items-worlds-chunks-blocks-players-and-entities)) |
| `host:display/write` | `host:display/write` | `message` (a system message, plain or styled, which `Ctx::tell` sends; a [plugin click](sdk/events.md#clicks-in-messages) in it raises `orewyn:player/message-click`), `action-bar`, `title` with subtitle and times, `clear-title`, `boss-bar` (show or change a numbered bar of the plugin), `remove-boss-bar`, `sidebar` (a title and at most 15 lines), `scored-sidebar` (a text of its own in place of each line's score), `clear-sidebar`, `team` (prefix, suffix, colour and members, on one client; a name is on one team, the one that listed it last), `ruled-team` (also who sees the name tags, whom members push and whether they see each other when invisible), `remove-team`, `below-name` and `list-scores` with their `clear-` forms (a number under names or in the tab list, at most 1024 a call, [ADR-0364](../adr/ADR-0364-scores-and-team-rules.md)), `player-time`, `player-weather`, `player-border` and a `reset-` for each, what one player sees in place of the world's time of day, weather and border ([ADR-0366](../adr/ADR-0366-per-player-environment.md)), `tab-header` and `tab-header-all` (the header and footer of the tab list, for one player or for all), `tab-entry` and `tab-entry-for` (the name, order and presence of a player in the list, as everyone or one viewer sees it), `hide-player`, `show-player`, `hide-player-from-all` and `show-player-to-all` (who sees a player, [hiding](sdk/data.md#hiding-players-npcs-and-entities)), `outline-player`, `clear-player-outline`, `outline-player-for-all` and `clear-player-outline-for-all` (a glowing outline in a team colour, [outlines](sdk/data.md#outlines)), `particle` (a particle without options, a centre, a spread and a count, for one player), `particles` (up to 2048 particles with options and velocities in one call), `sound`, `player-sound` and `npc-sound` (a vanilla or resource pack sound by name, from a place, a player or an NPC of the plugin, with category, volume, pitch and seed), `stop-sound` (by name, category, both or all); a plugin plays or stops at most 32 sounds a tick for one player; `server-links` and `server-links-for-everyone` set the links of the pause menu in place of those of the config, without a reconnect, and `clear-server-links` and `clear-server-links-for-everyone` take them away ([ADR-0381](../adr/ADR-0381-plugins-set-server-links.md)); `fake-blocks`, `fake-sign`, `clear-fake-blocks`, `clear-all-fake-blocks` and `block-crack` show one player blocks, sign text and break cracks that the world does not have ([ADR-0365](../adr/ADR-0365-plugins-show-fake-blocks.md), [guide](sdk/events.md#fake-blocks)) |
| `host:blocks/read` | `host:blocks/read` | `state-id` and `state-name` (a block state by name, such as `minecraft:oak_log[axis=y]`), `blocks` and `biomes` (many positions in one call), `height` (a heightmap for many columns), `collide` (how far boxes get before the blocks stop them, with the `physics` of the world, at most 65536 swept blocks a call); `light`, `block-entities`; `fetch` (at most 64 chunks a tick, not in decide) makes chunks that are not loaded readable during the next tick. Reads never load a chunk into the world |
| `host:blocks/write` | `host:blocks/write` | `set` blocks at the end of the tick (a temporary world [loads the chunks that are written](worlds.md#templates-and-copies)), with or without neighbour updates, at most 32768 blocks for each plugin and tick; `set-block-entities` (at most 4 MiB a tick, each compound naming its `id`) and `wake` (one message in the next tick, which the SDK uses to split large builds); `explode` (power at most 16, with or without fire and block damage), `strike-lightning` (harmless or not), `break-naturally`, `bone-meal`, `grow-tree` and `level-event` ([what a plugin causes](sdk/data.md#causing-what-vanilla-causes)); `spawn-tnt` and `spawn-falling-block` ([guide](sdk/data.md#tnt-items-projectiles-falling-blocks-and-minecarts)) |
| `host:http/serve` | `host:http/serve` | `respond` to an HTTP request ([Serve HTTP](#serve-http)); decide cannot call it |
| `host:http/send` | `host:http/send` | `send` an HTTP request; the answer comes in a later tick ([Send HTTP](#send-http)); decide cannot call it |
| `host:instance/read` | `host:instance/read` | `offline-mode`: whether players join without an account (`online-mode = false` and no proxy forwarding); `orewyn-version` and `minecraft-version`; `tick-time-micros`: the average of the last 100 ticks, 0 before the first ends; `max-players`; `plugins`: the IDs of the plugins that run, one on each line; `plugin-versions`: `id version` of each, one on each line; `instance-name`: `cluster.name`, empty when unset. `autosave`: whether the saving between ticks is on; `ticking`: the tick rate, whether the game is frozen, and the ticks left of a step and a sprint. Decide may call all of them |
| `host:instance/manage` | `host:instance/manage` | `set-tick-rate` (1 to 10000), `set-frozen`, `step` and `sprint`, as `/tick` does ([ticks](sdk/data.md#the-ticks-of-the-instance)); they apply during the tick and are not saved; decide cannot call them |
| `host:instance/operate` | `host:instance/operate` | `stop`; `save-all`, whose answer is a later message; `set-autosave`; `set-idle-timeout`, refused on a game instance ([operate](sdk/data.md#stop-save-and-the-idle-timeout)); they apply during the tick and are not saved; decide cannot call them |
| `host:instance/backups` | `host:instance/backups` | `start` a backup and read `status` ([operations](sdk/data.md#backups-pre-generation-and-the-profiler)); decide cannot call them |
| `host:instance/pregeneration` | `host:instance/pregeneration` | `start-around-spawn`, `start-around`, `start-border`, `pause`, `resume`, `cancel` and `runs`; decide cannot call them |
| `host:instance/profiler` | `host:instance/profiler` | `start`, `stop`, `running` and `report`; decide cannot call them |
| `host:rays/query` | `host:rays/read` | `trace`: the first block, fluid, entity or player on each of many lines, with the point and the side, in the call; decide may call it ([rays](sdk/data.md#rays)) |
| `host:vibrations/listen` | `host:vibrations/read` | Listeners in blocks and in the plugin's mobs hear steps, landings, blocks, chests, projectiles and gliding players, one tick later for each block ([vibrations](sdk/data.md#hear-vibrations)) |
| `host:registry/read` | `host:registry/read` | `block` and `item` (properties), `tag` and `tagged` (block, item, fluid, biome, enchantment and entity type tags, with what data packs add), `correct-tool`, `with-property` (a state with one property changed), `biome-id`, `biome-name` and `biome-climate`; decide may call them |
| `host:cache/shared` | `host:cache/use` | `get`, `claim`, `wait` and `put` of the values that the copies of a plugin share; works in a generator and a job; decide may call them ([generators](sdk/generators.md#share-values-between-the-copies)) |
| `host:vanilla-data/files` | `host:vanilla-data/read` | `list`, `size` and `read` (at most 1 MiB from an offset) of the files of `data/vanilla/<version>`; works in a generator and a job; decide may call them ([Vanilla data](sdk/data.md#vanilla-data)) |
| `host:structures/saved` | `host:structures/read` | `read` (at most 1 MiB from an offset) of the file that a structure block saved, empty when none did; works in a generator and a job |
| `host:data-packs/files` | `host:data-packs/read` | `list`, `count` and `read` (at most 1 MiB from an offset) of the files of the data packs; works in a generator and a job; decide may call them ([Data packs](sdk/data.md#data-packs)) |
| `host:old-chunks/read` | `host:old-chunks/read` | `old`: the stored chunk of an older version at a position, or no bytes; for a generator ([generators](sdk/generators.md#blend-with-old-chunks)) |
| `host:placeholders/read` | `host:placeholders/read` | `get`: the named texts that plugins set for a player, at most 64 keys, as the last tick left them; decide may call it ([guide](sdk/data.md#show-other-plugins-values)) |
| `host:placeholders/write` | `host:placeholders/write` | `set` and `clear`: the plugin's own values for a player, at the end of the tick; one line of at most 256 bytes, 64 names for each plugin and player ([ADR-0378](../adr/ADR-0378-placeholders.md)) |
| `host:access/read` | `host:access/read` | `operators`, `bans`, `ip-bans`, `whitelist`, `whitelist-on`, and `find`, the UUID of a player on a list or, in offline mode, of any name; decide may call them ([guide](sdk/data.md#operators-bans-and-the-whitelist)) |
| `host:access/write` | `host:access/write` | `op`, `deop`, `ban`, `pardon`, `ban-ip`, `pardon-ip`, `whitelist-add`, `whitelist-remove`, `set-whitelist` and `reload-whitelist`: the changes of the built-in commands, at the end of the tick. A plugin with it can make anyone an operator; decide cannot call it |
| `host:permissions/read` | `host:permissions/read` | `declared`: every named permission with its operator level, description and plugin; decide may call it ([guide](sdk/data.md#permissions-of-players)) |
| `host:permissions/write` | `host:permissions/write` | `set`: what the plugin allows and denies to a player until it leaves, up to 4096 names, with `*` for many; applies at the end of the tick. A plugin with it can let anyone run any plugin command that has a permission; decide cannot call it ([guide](sdk/data.md#permissions-of-players)) |
| `host:profiles/lookup` | `host:profiles/read` | `by-name` and `by-uuid`: the UUID, name and signed skin of a player, online or not; the answer comes in a later tick ([guide](sdk/data.md#look-up-profiles)); at most 8 open for each plugin; decide cannot call it |
| `host:database/query` | `host:database/use` | `submit` a request to the shared database; the reply comes in a later tick ([database guide](database.md)); decide cannot call it |
| `host:settings/read` | `host:settings/read` | `get` a setting of the plugin's `config.toml`, `keys`, `files`, `file` and `tree`; decide may call them |
| `host:settings/write` | `host:settings/write` | `add` a key to a TOML, JSON or YAML file of the plugin's own folder when it is not set |
| `host:clients/manage` | `host:clients/manage` | `kick` a player with a styled reason, `teleport` a player within its world (a setback: moves are dropped until the client confirms), `set-game-mode`, `set-abilities`, `ping` (the answer raises `orewyn:player/pong`), `send-payload` (a `namespace:path` channel and at most 32767 bytes), `store-cookie` (a `namespace:path` name and at most 5120 bytes), `transfer` (a host and a port) and `send-to-instance` (a game instance of the proxy, on the same connection) |
| `host:players/state` | `host:players/state` | `vitals` (`health`, `max-health`, `absorption`, `food`, `saturation`, `level`, `progress`, `total`), `effects`, the base value of an `attribute`, its `attribute-value` with everything on it and its `attribute-modifiers` of a player, as the last tick left them; decide may call them |
| `host:progress/read` | `host:progress/read` | a player's `advancement` and `statistic`; decide may call them ([guide](sdk/events.md#a-players-progress-and-toasts)) |
| `host:progress/write` | `host:progress/write` | `grant`, `revoke`, `set-statistic`, `add-statistic`, `used-ender-eye`, `villager-trade` and `toast` |
| `host:progress/write` | `host:progress/write` | `grant`, `revoke`, `set-statistic`, `add-statistic`, `used-ender-eye`, `toast`, `give-recipe` and `take-recipe` |
| `host:players/change` | `host:players/change` | `set-vitals` (health, food, saturation, level, progress; health 0 kills), `damage` (a damage type such as `starve`, above 0 and at most 1024), `give-experience`, `add-experience` (signed points or levels; taken points leave the total), `add-effect`, `remove-effect`, `clear-effects`, `set-attribute` and `reset-attribute` (any vanilla attribute; kept through a death, not through a rejoin), `add-attribute-modifier` and `remove-attribute-modifier` (of the same attributes, 64 an attribute at most) and `set-velocity` (at most 3.9 blocks per tick on each axis, which movement validation allows); the dead are left as they are |

Config under `[regions]`: `simulation-distance-chunks` (10). Under `[tick]`: `workers` (0, the cores). See the [config reference](../reference/config.md).

## Replace a plugin while the instance runs

A WebAssembly plugin reloads without a restart. Put the new `.wasm` file in the plugin folder (write it to a temporary name and rename it over the old file, so that the watcher never reads half a file), or edit `orewyn.toml`. A toggle or a permission change in the config is a reload like a changed file.

```toml
[plugin-reload]
enabled = true            # turn the watcher off with false
poll-ms = 1000            # how often to look for changes
debounce-ms = 500         # wait this long after the last change, so a copy of many files is one set
budget-ms = 25            # roll back a reload that takes longer; under 50
save-interval-ticks = 100 # save the state of every plugin this often, to recover from a trap
state-max-mib = 16        # the most state a plugin may save

[plugins]
cache-dir = "cache/plugins"  # compiled plugins; empty turns the cache off
```

What happens:

1. All files that changed within `debounce-ms` are one reload set. The host checks the whole set against the plugins that run. If one check fails, nothing changes and the log says why (`reload refused, nothing changed: ...`). The same files are not tried again until a file changes.
2. Between two ticks the host saves the state of each old copy, starts the new copy and restores the state into it. If any step fails or the total is over `budget-ms`, the old plugin keeps running and the log names the plugin, the step and the reason (`the reload was rolled back and nothing changed: ...`).
3. On success the log has `reload applied between two ticks`. Players stay connected.

[Timers](sdk/events.md#timers) stay pending through a reload, unless it disables or removes the plugin.

Read the log:

| Line | Meaning |
|---|---|
| `a change to the plugin files or the config was seen` | A reload set is starting. |
| `reload refused, nothing changed: <why>` | A check failed. Fix the files; the next change starts a new try. |
| `the reload was rolled back and nothing changed: <step>: <why>` | A save, a restore, a migration or the budget failed. |
| `reload applied between two ticks` | Done. `took` is the pause. |
| `the kernel has not answered a reload, so the next one waits` | No tick has started for 10 s after a set was ready. Later changes apply after the answer. Find out why the tick loop stalls. |
| `the plugin has no state hooks` | The plugin loses its memory state at a reload. |
| `package loaded from the cache, nothing compiled` | The cache was used; the other line, `compiled and cached`, is a cold start. |

Common refusals: a contract that a dependent needs is gone or has a new major version; a permission that the config does not approve; a component with a changed layout and the same version, a lower version, or no migration from the running version; a component that another plugin reads changes version before the reader does.

Native plugins never reload. Changing their toggle applies at the next start, and the log says so. The same applies to the toggle of a [plugin that a world uses](#plugins-that-a-world-uses).

The cache directory holds native code that the host loads without further checks. Let only the user that runs the instance write to it. The instance makes the directory for that user alone. It does not use one that the group or everyone can write to, and the plugins then compile at every start: run `chmod go-w` on the directory.

### Write a plugin that reloads

- Export `orewyn:lifecycle/state` (world `stateful-plugin`) to keep memory state. `save` returns the state as one list of bytes; `restore` receives those bytes and the version that saved them, so new code can read an old format. Keep the state small: the pause grows by about 2 ms for each MiB.
- A component defined by the plugin has `version` (default 1) in its manifest. To change its layout, raise the version, list the old versions in `migrates-from`, and export `orewyn:lifecycle/migrate` (world `migrating-plugin`): `migrate(component, from-version, rows, bytes)` returns the same number of rows in the new layout. A plugin that reads the component declares `read-versions` in its query, and must reload in the same set as the owner.
- To drop a component, list it in `dropped-components`. A component that another plugin reads cannot be dropped.
