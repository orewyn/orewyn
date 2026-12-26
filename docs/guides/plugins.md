# Plugins: install, toggle, approve, limit

This guide is for admins and for people who write plugins. It describes plugins at instance scope, world scope and region scope, hot reload, and the test plugins. The design is in [plugins](../design/plugins.md).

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

orewyn still holds most of vanilla survival itself. Each part has an ID under `[plugins]`, so an instance that needs none of it, such as one for a minigame, turns it off. All are on by default ([ADR i1526](../adr/i1526-each-part-of-survival-has-a-switch.md)).

```toml
[plugins]
"vanilla:hunger" = false
"vanilla:daylight" = false
```

| ID | What `false` stops |
|---|---|
| `vanilla:worldgen` | The vanilla generators; one, such as `vanilla:nether`, turns off alone. A world that names one that is off stops the start. |
| `vanilla:mobs` | What mobs do; natural spawning, the animals of new chunks, monster spawners and phantoms. `/summon`, spawn eggs and the spawn rules of plugins still work. `vanilla:mobs/<name>` stops only what that mob does. |
| `vanilla:redstone` | Circuits, pistons, hoppers and dispensers. |
| `vanilla:growth` | Plants and grass growing and spreading, leaf decay, farmland drying, ice and snow forming and melting, dripstone, coral dying, eggs hatching and bone meal. A plant still breaks when its support goes. |
| `vanilla:fire` | Fire burning out and spreading, and lava setting blocks alight. A fire that is lit stays and hurts. |
| `vanilla:copper` | Copper ageing. An axe and wax still work. |
| `vanilla:crafting` | The vanilla recipes, so furnaces, brewing stands, stonecutters, smithing tables, grindstones, looms and campfires make nothing; anvils, enchanting tables, cartography tables and beacons do nothing. Screens still open and hold items, and recipes of plugins still work. A plugin that claims a furnace, brewing stand or enchanting table runs it ([stations](sdk/blocks.md#station-blocks)). |
| `vanilla:hunger` | Exhaustion, starving, the healing from food and on peaceful, and the food and saturation of eating and of the saturation effect. A food that can be eaten is still used up with its effects, and plugins still hear [`orewyn:player/exertion`](sdk/events.md) and set the food. |
| `vanilla:daylight` | The day cycle and weather that changes by itself. `/time`, `/weather`, plugins and the game rules still set the values. |
| `vanilla:sleep` | Beds, which then do nothing and set no respawn point, and the night that sleepers skip. A plugin still [puts players to bed and sets respawn points](sdk/events.md#sleep-and-respawn-points). |
| `vanilla:advancements` | Vanilla's advancements. Those of plugins stay. |
| `vanilla:statistics` | Counting vanilla's statistics. Plugins still change statistics. |
| `vanilla:recipe-book` | Recipes that unlock by crafting or by a vanilla advancement. `/recipe` and plugins still unlock them. |
| `vanilla:portals` | Lighting a Nether portal, filling an end portal frame, and the links between worlds, so no portal travels. |
| `vanilla:loot` | The loot of containers of structures. The chest keeps its table, and fills once the part is on again. What a broken block or a killed mob drops stays. |
| `vanilla:fishing` | Fish that bite. A rod still casts and pulls entities. |
| `vanilla:commands` | Every built-in command but `help`, `list`, `stop`, `op`, `deop`, `kick`, the bans, the whitelist, `save-*`, `backup`, `pregenerate`, `profiler`, `instance`, `transfer` and `setidletimeout`; also functions. Commands of plugins stay. |

These are read at start: a change needs a restart.

## Approve permissions

A plugin lists the permissions it needs in its manifest. By default `plugins.approve-all-permissions = true` approves every permission a plugin asks for, to keep local testing easy, and the server logs a warning at start ([ADR 0063](../adr/0063-approve-all-permissions-by-default.md)). Set it to `false` and the plugin does not start until the config approves every one of its permissions. An unapproved permission is logged, and the plugin stays off. The approvals below also work with the default.

TOML cannot hold `"a:b" = true` and a table `[plugins."a:b".permissions]` together ([ADR 0027](../adr/0027-plugin-config-tables.md)). To approve permissions, write the plugin key as a table:

```toml
[plugins."namespace:name"]
enabled = true
permissions = { approved = ["host:players/read"] }
```

Permissions in 0.0.2:

| Permission | Allows |
|---|---|
| `host:database/use` | Using the shared database ([database guide](database.md)). The plugin's SQL can name the tables of other plugins. |
| `host:http/serve` | Answering the HTTP requests for the plugin's own path ([Serve HTTP](#serve-http)). |
| `host:http/send` | Sending HTTP requests to the hosts that the config lists ([Send HTTP](#send-http)). |
| `host:instance/read` | Reading facts about the instance: offline mode, versions, tick time, player limit, instance name and the plugins that run with their versions. |
| `host:old-chunks/read` | Reading the chunks of an older version, for a generator that blends with them. |
| `host:registry/read` | Reading tags and properties of blocks and items. |
| `host:vanilla-data/read` | Reading the files of the extracted vanilla data ([Vanilla data](sdk/data.md#vanilla-data)). |
| `host:log/write` | Writing lines to the instance log. A component that imports the log needs it. |
| `host:players/read` | Reading `host:player/profile` and `host:player/connection` in a query. |
| `host:components/write:<component>` | Writing a component that the plugin does not define. |

## Serve HTTP

A plugin with the permission `host:http/serve` answers HTTP requests. The instance listens; the plugin opens no socket. Turn the listener on in `orewyn.toml`:

```toml
[http]
enabled = true
# bind = "127.0.0.1"
# port = 8765
```

The plugin `acme:shop` gets every request under `http://127.0.0.1:8765/acme/shop/`, with the path below that prefix. Only its instance-scope copy serves. The SDK side is in [Data](sdk/data.md#serve-http).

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

`orewyn.toml` holds what the instance needs to know about a plugin: whether it is on, its permissions, scope, worlds, band and database tables. Everything else is in the plugin's own folder next to the packages, named after its ID with `.` for `:` and `/`:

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

`config.toml` holds the plugin's settings:

```toml
max-speed = 0.7
alerts = true
exempt-worlds = ["orewyn:lobby", "orewyn:arena"]
```

Values are read as text; a list arrives as `orewyn:lobby,orewyn:arena`. A plugin reads nested tables and lists as a tree, with the line of each value, so its messages can point into your file. A plugin also reads the settings of its parent IDs for keys it does not set (`acme:guard/fly` reads `acme.guard/config.toml`). A plugin reads only these, through the permission `host:settings/read` ([ADR 0580](../adr/0580-a-folder-for-each-plugin.md)).

Limits: 64 files and 8 MiB for each folder, paths of up to four parts made of letters, digits, `.`, `_` and `-`. Symbolic links and other names are skipped with a warning.

The instance reads the folders again every second. A change reaches the plugin without a restart; a `config.toml` that is not valid TOML is logged and the plugin keeps what it had. A plugin with `host:settings/write` can add keys that are not there, such as those of a new version, and never changes or removes yours, comments included ([ADR i0527](../adr/i0527-nested-settings-and-changes.md)).

## Limits

```toml
[plugin-limits]
soft-deadline-ms = 5        # a call over this is logged
hard-deadline-ms = 20       # a call over this traps (must be under 25)
job-deadline-ms = 10000     # a job beside the tick over this is stopped (at most 60000)
memory-mib = 64             # for each plugin copy
traps-before-disable = 3    # then the plugin and its hard dependents are turned off
```

These are the limits of every plugin. A plugin that needs more says so in its manifest, and gets it only when you allow it for that plugin ([ADR 0651](../adr/0651-plugins-ask-for-higher-call-limits.md)):

```toml
[plugins."namespace:name"]
raise-limits = true    # off by default; approve-all-permissions does not turn it on
```

Without it the plugin runs with the limits above, and the log says what it asked for. Allow it only for plugins that you trust: a call usually holds the tick, so a call over 50 ms makes the tick late for every player. The key applies to that exact plugin ID, not its children. The log names each plugin that has raised limits.

A trap costs one status answer: the edge answers with the other plugins' values or the defaults. A player who has joined stays connected. After a trap the plugin gets a new copy, so it loses its memory. When a plugin reaches the trap limit the instance logs an error with the target `orewyn::alert`.

## What startup refuses

The instance does not start, and names the plugins and the contract, when:

- a package has no valid manifest, or two packages supply one plugin ID;
- a plugin requires a contract that nobody provides, or only at another version;
- the dependency graph has a cycle;
- two plugins provide an exclusive contract;
- two plugins set the same field of an event, or two define the same component.

A plugin that only fails to load (it imports something its manifest does not declare, or its code reads more than the manifest declares) is left out, with its hard dependents, and the instance starts without it.

## The plugins in this repository

The crates in `test/plugins/` are fixtures of the tests, not plugins to install.

## Build the test plugins

```sh
rustup target add wasm32-wasip2   # once; cargo xtask plugins checks and tells you if it is missing
cargo xtask plugins
```

The command builds the test plugins for `wasm32-wasip2` and writes packages to `test/plugins/target/packages/`, where the tests load them from. Run it again after `wit/` changes, such as after a pull: a host turns a plugin of an older contract off, so the tests refuse a package that is older than `wit/`.

## Write a plugin

Plugins are written with the [Rust SDK](sdk/getting-started.md) (preview, since 0.0.8): `cargo orewyn new`, `cargo orewyn build`, `cargo orewyn test`. The templates in `templates/` are written on it. Most test plugins in `test/plugins/*` use `orewyn_shared::guest` and a `manifest.toml` on purpose: they test the host at the level of the raw bindings (traps, deadlines, bad calls), which the SDK would hide. `cargo xtask plugins` adds the manifest of an `orewyn.toml` or `manifest.toml` to the package as the `orewyn:manifest` section ([ADR 0026](../adr/0026-manifest-in-a-custom-section.md)). Each raw build supports one world, chosen by a feature of `orewyn_shared::guest`; the entry point is `init(id)`, `start(context)` and `tick(input)`, in `wit/plugin.wit`.

## Scope and worlds

A plugin runs at instance scope by default: one copy. A plugin that declares itself world-safe can run at world scope: one copy in each world where it is enabled.

```toml
# the manifest
[scaling]
safe = ["world"]
```

```toml
# the config
[plugins."acme:bedwars"]
scope = "world"                              # instance (default) or world
worlds = ["orewyn:arena", "acme:match-*"]     # an entry can end with *
```

- A plugin at world scope is world-safe: it keeps no state that depends on other worlds. Each copy sees only the events, the query rows and the contract calls of its world. Copies talk through `host:bus/send`.
- `worlds` applies at every scope. An instance-scope plugin with `worlds` gets the events and rows of the listed worlds only. A foundation with no `worlds` runs in all worlds. An extension with none runs in the default world only, and the log says so once.
- A child ID inherits `scope` and `worlds` from its parent. A setting on the child wins.
- Scope is fixed at start. Changing it needs a restart until hot reload (0.0.7).

### Read a scope refusal

The instance does not start, and the message names the plugin, when:

- `scope` is not one the manifest declares: `acme:bedwars is set to scope = "world", but its manifest declares only: instance`;
- `scope = "region"` and the manifest declares only `instance` or `world`: `declares only: world`;
- a region-scope plugin subscribes to an event without a world, such as `orewyn:status/ping`;
- a world-scope plugin subscribes to `orewyn:status/ping`, which has no world;
- a world-scope plugin provides a contract with a function that has no handle, so a call cannot find its copy (the message names the function);
- a `worlds` entry without `*` names no persistent world.

### Host contracts for worlds

| Contract | Permission | What it does |
|---|---|---|
| `host:worlds/read` | `host:worlds/read` | `all`, `lookup`, `id`, `kind`, `spawn`, `time`, `weather`, `difficulty`, `rule`, `border`, `player-count`, `world-of` |
| `host:worlds/manage` | `host:worlds/manage` | `create` a temporary world (empty or from a template), `reset` it, `unload` it, `move-player`, `move-player-to`, `keep-chunk` and `release-chunk` (at most 256 chunks for each plugin, [ADR i0521](../adr/i0521-world-and-chunk-events.md)), and set the [settings of a world](worlds.md#settings-of-a-world) |
| `host:saved-worlds/manage` | `host:saved-worlds/manage` | `create`, `load`, `copy` and `all`: worlds that outlast a restart ([worlds guide](worlds.md#saved-worlds)) |
| `host:saved-worlds/delete` | `host:saved-worlds/delete` | `delete-world`: delete a saved world and its files |
| `host:templates/write` | `host:templates/write` | `save-template`: write a copy of a template as a new template ([worlds guide](worlds.md#templates-and-copies)) |
| `host:storage/write` | `host:storage/write` | `save-world`, `set-stored-blocks` and `export-world` ([worlds guide](worlds.md#save-and-export-a-world-from-a-plugin)) |
| `host:players/message` | `host:players/message` | `send` a system message (not chat) to a player |
| `host:bus/send` | `host:bus/send` | `send` bytes to the copy of the same plugin in another world, or `send-region` to the copy in another region of the same world |
| `host:schedule/timers` | `host:schedule/timers` | Named [timers](sdk/events.md#timers), once or repeating; the host keeps them across a reload and a trap, not across a restart; at most 1024 pending for each plugin and world; decide cannot call it |
| `host:clients/read` | `host:clients/read` | `game-mode`, `abilities`, `client-info` (brand, registered channels, client settings, the signed skin of the join), `operator-level` (1 to 4 from `ops.json`, 0 for none) `latency` (keep-alive round trip) and `stance` (sneaking, sprinting, swimming, gliding) of a player; decide may call them |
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
| `orewyn:player/edit-stand` | none | A player is about to put an item on an armour stand or item frame, take one or turn it. Cancel it and both stay as they were |
| `orewyn:player/break-hanging`, `place-hanging` | none | A player is about to break or hang a frame or painting. Cancel it and nothing changes |
| `orewyn:player/drop-item` | none | A player is about to drop an item. Cancel it and the item stays where it was |
| `orewyn:player/pickup-item` | none | A player is about to pick up an item, an arrow or a trident. Cancel it and it stays where it is |
| `orewyn:player/consume-item` | none | A player has finished eating or drinking. Cancel it and the item and the food bar stay as they were |
| `orewyn:player/damage-item` | none | An item is about to lose durability, or with `breaks` to break. Cancel it and the item stays as it is |
| `orewyn:player/effect-change` | none | A player is about to get or lose a status effect (`action`). Cancel it and the effects stay as they are; `amplifier` and `duration` change what the player gets |
| `orewyn:player/toggle-sneak`, `toggle-sprint`, `jump`, `settings` | none | A player starts or stops sneaking or sprinting, jumps, or changes the client's settings; react only |
| `orewyn:player/push` | none | The server gives a player's own client a velocity, such as knockback, an explosion or a launch, before the moves that it explains; react only |
| `orewyn:player/toggle-glide`, `toggle-flight`, `swap-hands` | none | A player starts or stops gliding or flying, or trades the items of its hands. Cancel it and nothing changes; a landing cannot be cancelled |
| `orewyn:player/teleport`, `game-mode` | none | A player is about to be teleported or to get another game mode. Cancel it and nothing changes |
| `host:dialogs/write` | `host:dialogs/write` | `show` a dialog and `close` it. Every vanilla type: buttons of any number (`multi_action`), `notice`, `confirmation`, `dialog_list` and `server_links`; text and items in the body; inputs (text of one or several lines, checkbox, one of several options, slider); the settings external title, close with Escape, pause and after action. A button answers, which is the event `orewyn:player/dialog-answer` with the ID of the plugin and the value of each input, or does what the client does itself: open a web address (the client asks first), copy to the clipboard, suggest a command, run a command (as the player, with the player's permissions; the client shows a command that needs an operator level and asks before it runs), or show another dialog. The host takes an answer only to a dialog it showed, only values that fit, and once when the click closes the dialog. `open-book` opens a written book of 1 to 100 styled pages that the player does not get, and `open-sign-editor` opens a sign editor with four starting lines and no sign in the world; what the player leaves in it is the event `orewyn:player/sign-answer` |
| `host:resource-packs/write` | `host:resource-packs/write` | `offer` a resource pack (an `https` URL, its SHA-1, a prompt, whether it is required) and `remove` it; a plugin numbers its packs from 0 to 15. The client's answer is the event `orewyn:player/resource-pack`, and a player who declines a required pack is disconnected. The packs go when the plugin stops or the player leaves the instance |
| `host:menus/write` | `host:menus/write` | `open` a menu of 1 to 6 rows with a title and items (any component: name, lore, head, model data) or change the open one, `open-screen` the same on another vanilla screen (hopper, anvil and others), and `close` it. A click moves no item of the menu. `open-with-slots` marks slots that the player may fill and empty, `slot-items` reads what lies in them, and it goes back to the player when the menu closes ([ADR i1014](../adr/i1014-open-menu-slots.md)). Clicks, the anvil's text field and closing are the events `orewyn:player/menu-click`, `orewyn:player/menu-text` and `orewyn:player/menu-closed`, with the ID of the plugin that opened the menu. `open-station` opens a working crafting table, stonecutter, cartography table, smithing table or ender chest with no block ([ADR i1013](../adr/i1013-menu-screens-and-stations.md), [guide](sdk/events.md#menus-and-stations)) |
| `host:inventory/read` | `host:inventory/read` | `player` (slots 5 to 45: armour, main part, hotbar, off hand), `selected` (the held hotbar slot) and `container` (a chest, barrel, furnace or other container block in a loaded chunk, both halves of a double chest); decide may call them |
| `host:inventory/write` | `host:inventory/write` | `set` slots, `give` (what does not fit drops at the player's feet), `take` a count of an item, `clear`, `select` a hotbar slot, `set-container` and `clear-container`, at the end of the tick, at most 4096 calls and 4 MiB of components for each plugin and tick. A `set` leaves a slot alone that a player changed under it, so writing back what was just read never duplicates; contents kept over ticks overwrite, and a move between two places is not atomic ([ADR i0440](../adr/i0440-plugins-change-inventories.md)) |
| `host:npcs/write` | `host:npcs/write` | `spawn` a player NPC in a world, or change the one with this number (name of 1 to 16 characters, place, signed skin, skin layers, sneaking), and `remove` it. `look` makes it any other kind of entity, with a size, a pose and the look of that kind ([NPCs of other kinds](sdk/data.md#npcs-of-other-kinds)). `hide`, `show`, `hide-from-all` and `show-to-all` decide who sees it ([ADR i0516](../adr/i0516-plugins-hide-entities-from-viewers.md)); `outline`, `clear-outline`, `outline-for-all` and `clear-outline-for-all` give it a glowing outline ([outlines](sdk/data.md#outlines)). `equip` dresses it with packed items, `name-shown` hides or shows its name tag, `viewer-skin` shows each viewer their own skin on it, `animate` swings an arm or flashes it, and `turn` turns it for one viewer ([ADR i0530](../adr/i0530-npcs-are-clicked-dressed-and-animated.md)). A hit or a use of it is the event `orewyn:player/attack` or `interact-entity` ([events](sdk/events.md#fights)). At most 256 for each plugin. It goes when its world unloads or its plugin is disabled. SDK: `ctx.spawn_npc` with `orewyn::npcs::Npc` ([guide](sdk/data.md#player-npcs)). |
| `host:entities/read` | `host:entities/read` | `entity` (type, position and rotation) and `component` of an entity that this plugin spawned, and `entities`, all of them in a world with their velocity, health and components, as the last tick left it; decide may call them |
| `host:entities/write` | `host:entities/write` | `spawn` an entity of any vanilla type but `player` under a number of the plugin, `teleport` and `remove` it, `describe` how a display or interaction entity looks, `attach` and `detach` components that the plugin defines, `hide`, `show`, `hide-from-all` and `show-to-all` to decide who sees it, and `outline`, `clear-outline`, `outline-for-all` and `clear-outline-for-all` for a glowing outline ([outlines](sdk/data.md#outlines)). At most 1024 for each plugin. It goes when its world unloads or its plugin is disabled, and is not saved. SDK: `ctx.spawn_entity` ([guide](sdk/data.md#entities-of-a-plugin)). |
| `host:data/read` | `host:data/read` | `world`, `chunk` and `block`: the values that plugins stored on a world, or on a loaded or fetched chunk and its blocks, `player`: those of a player by UUID, online or not, and `entity` and `any-entity`: those of an entity, named by its plugin and number or by its UUID, as the last tick left them; decide may call them |
| `host:data/write` | `host:data/write` | `set-world`, `set-chunk`, `set-block`, `set-player` and `set-entity`: one key at the end of the tick, saved with its owner; the plugin's own keys, and others' only when shared. At most 32 KiB for a world, chunk, block, player or entity, 1 MiB for a chunk, and 4096 values and 4 MiB for each plugin and tick ([ADR i0800](../adr/i0800-data-that-plugins-store.md), [ADR i1010](../adr/i1010-data-that-plugins-store-on-players.md), [ADR i1034](../adr/i1034-data-that-plugins-store-on-entities.md), [guide](sdk/data.md#values-on-items-worlds-chunks-blocks-players-and-entities)) |
| `host:display/write` | `host:display/write` | `message` (styled; a [plugin click](sdk/events.md#clicks-in-messages) in it raises `orewyn:player/message-click`), `action-bar`, `title` with subtitle and times, `clear-title`, `boss-bar` (show or change a numbered bar of the plugin), `remove-boss-bar`, `sidebar` (a title and at most 15 lines), `scored-sidebar` (a text of its own in place of each line's score), `clear-sidebar`, `team` (prefix, suffix, colour and members, on one client; a name is on one team, the one that listed it last), `ruled-team` (also who sees the name tags, whom members push and whether they see each other when invisible), `remove-team`, `below-name` and `list-scores` with their `clear-` forms (a number under names or in the tab list, at most 1024 a call, [ADR i0517](../adr/i0517-scores-and-team-rules.md)), `player-time`, `player-weather`, `player-border` and a `reset-` for each, what one player sees in place of the world's time of day, weather and border ([ADR i0519](../adr/i0519-per-player-environment.md)), `tab-header` and `tab-header-all` (the header and footer of the tab list, for one player or for all), `tab-entry` and `tab-entry-for` (the name, order and presence of a player in the list, as everyone or one viewer sees it), `hide-player`, `show-player`, `hide-player-from-all` and `show-player-to-all` (who sees a player, [hiding](sdk/data.md#hiding-players-npcs-and-entities)), `outline-player`, `clear-player-outline`, `outline-player-for-all` and `clear-player-outline-for-all` (a glowing outline in a team colour, [outlines](sdk/data.md#outlines)), `particle` (a particle without options, a centre, a spread and a count, for one player), `particles` (up to 2048 particles with options and velocities in one call), `sound`, `player-sound` and `npc-sound` (a vanilla or resource pack sound by name, from a place, a player or an NPC of the plugin, with category, volume, pitch and seed), `stop-sound` (by name, category, both or all); a plugin plays or stops at most 32 sounds a tick for one player; `server-links` and `server-links-for-everyone` set the links of the pause menu in place of those of the config, without a reconnect, and `clear-server-links` and `clear-server-links-for-everyone` take them away ([ADR i0539](../adr/i0539-plugins-set-server-links.md)); `fake-blocks`, `fake-sign`, `clear-fake-blocks`, `clear-all-fake-blocks` and `block-crack` show one player blocks, sign text and break cracks that the world does not have ([ADR i0518](../adr/i0518-plugins-show-fake-blocks.md), [guide](sdk/events.md#fake-blocks)) |
| `host:blocks/read` | `host:blocks/read` | `state-id` and `state-name` (a block state by name, such as `minecraft:oak_log[axis=y]`), `blocks` and `biomes` (many positions in one call), `height` (a heightmap for many columns), `collide` (how far boxes get before the blocks stop them, with the `physics` of the world, at most 65536 swept blocks a call); `light`, `block-entities`; `fetch` (at most 64 chunks a tick, not in decide) makes chunks that are not loaded readable during the next tick. Reads never load a chunk into the world |
| `host:blocks/write` | `host:blocks/write` | `set` blocks at the end of the tick (a temporary world [loads the chunks that are written](worlds.md#templates-and-copies)), with or without neighbour updates, at most 32768 blocks for each plugin and tick; `set-block-entities` (at most 4 MiB a tick, each compound naming its `id`) and `wake` (one message in the next tick, which the SDK uses to split large builds); `explode` (power at most 16, with or without fire and block damage), `strike-lightning` (harmless or not), `break-naturally`, `bone-meal` and `grow-tree` ([what a plugin causes](sdk/data.md#causing-what-vanilla-causes)) |
| `host:http/serve` | `host:http/serve` | `respond` to an HTTP request ([Serve HTTP](#serve-http)); decide cannot call it |
| `host:http/send` | `host:http/send` | `send` an HTTP request; the answer comes in a later tick ([Send HTTP](#send-http)); decide cannot call it |
| `host:instance/read` | `host:instance/read` | `offline-mode`: whether players join without an account (`online-mode = false` and no proxy forwarding); `orewyn-version` and `minecraft-version`; `tick-time-micros`: the average of the last 100 ticks, 0 before the first ends; `max-players`; `plugins`: the IDs of the plugins that run, one on each line; `plugin-versions`: `id version` of each, one on each line; `instance-name`: `cluster.name`, empty when unset. Decide may call all of them |
| `host:rays/query` | `host:rays/read` | `trace`: the first block, fluid, entity or player on each of many lines, with the point and the side, in the call; decide may call it ([rays](sdk/data.md#rays)) |
| `host:registry/read` | `host:registry/read` | `block` and `item` (properties), `tag` and `tagged` (block and item tags), `correct-tool`, `with-property` (a state with one property changed); decide may call them |
| `host:vanilla-data/files` | `host:vanilla-data/read` | `list`, `size` and `read` (at most 1 MiB from an offset) of the files of `data/vanilla/<version>`; works in a generator and a job; decide may call them ([Vanilla data](sdk/data.md#vanilla-data)) |
| `host:old-chunks/read` | `host:old-chunks/read` | `old`: the stored chunk of an older version at a position, or no bytes; for a generator ([generators](sdk/generators.md#blend-with-old-chunks)) |
| `host:placeholders/read` | `host:placeholders/read` | `get`: the named texts that plugins set for a player, at most 64 keys, as the last tick left them; decide may call it ([guide](sdk/data.md#show-other-plugins-values)) |
| `host:placeholders/write` | `host:placeholders/write` | `set` and `clear`: the plugin's own values for a player, at the end of the tick; one line of at most 256 bytes, 64 names for each plugin and player ([ADR i0534](../adr/i0534-placeholders.md)) |
| `host:profiles/lookup` | `host:profiles/read` | `by-name` and `by-uuid`: the UUID, name and signed skin of a player, online or not; the answer comes in a later tick ([guide](sdk/data.md#look-up-profiles)); at most 8 open for each plugin; decide cannot call it |
| `host:database/query` | `host:database/use` | `submit` a request to the shared database; the reply comes in a later tick ([database guide](database.md)); decide cannot call it |
| `host:settings/read` | `host:settings/read` | `get` a setting of the plugin's `config.toml`, `keys`, `files`, `file` and `tree`; decide may call them |
| `host:settings/write` | `host:settings/write` | `add` a key to a TOML file of the plugin's own folder when it is not set |
| `host:clients/manage` | `host:clients/manage` | `kick` a player with a reason, `teleport` a player within its world (a setback: moves are dropped until the client confirms), `set-game-mode`, `set-abilities`, `ping` (the answer raises `orewyn:player/pong`), `send-payload` (a `namespace:path` channel and at most 32767 bytes), `store-cookie` (a `namespace:path` name and at most 5120 bytes), `transfer` (a host and a port) and `send-to-instance` (a game instance of the proxy, on the same connection) |
| `host:players/state` | `host:players/state` | `vitals` (`health`, `max-health`, `absorption`, `food`, `saturation`, `level`, `progress`, `total`), `effects` and the base value of an `attribute` of a player, as the last tick left them; decide may call them |
| `host:progress/read` | `host:progress/read` | a player's `advancement` and `statistic`; decide may call them ([guide](sdk/events.md#a-players-progress-and-toasts)) |
| `host:progress/write` | `host:progress/write` | `grant`, `revoke`, `set-statistic`, `add-statistic` and `toast` |
| `host:players/change` | `host:players/change` | `set-vitals` (health, food, saturation, level, progress; health 0 kills), `damage` (a damage type such as `starve`, above 0 and at most 1024), `give-experience`, `add-effect`, `remove-effect`, `clear-effects`, `set-attribute` and `reset-attribute` (`max_health`, `movement_speed`, `sneaking_speed`, `movement_efficiency`, `water_movement_efficiency`, `jump_strength`, `gravity`, `step_height`; kept through a death, not through a rejoin) and `set-velocity` (at most 3.9 blocks per tick on each axis, which movement validation allows); the dead are left as they are |

Limits, under `[plugin-limits]`: `max-copies` (256), `bus-payload-bytes` (65536) and `bus-messages-per-tick` (1024).

### Region scope

`scope = "region"` gives a plugin one copy for each region of each world it runs in. The plugin declares `[scaling] safe = ["region"]` (region-safe includes world-safe).

```toml
[plugins."acme:lighting"]
scope = "region"

[plugins]
preset = "performance"   # first-party region-safe foundations at region scope
```

- Each copy gets its scope context at start: `scope = "region"`, the world, and `region-key` (a `u64`, starting at 1 in each world).
- A copy sees the rows and events of its region only. A handle of a player in another region fails with `outside-region`.
- `host:bus/send.send-region(key, bytes)` sends to the copy of the same plugin in region `key` of the same world. It arrives at the start of the next tick, in the order of (source world, source region, sequence number). A key that merged away forwards to the region that absorbed it; a key that no longer exists drops the message and logs it.
- State: keep what must survive in components. To keep state in memory across merges and splits, export `host:scope/region-hooks@0.1.0` (world `region-plugin`): `merge-out`, `merge-in`, `split-out` and `split-in` pass bytes that you serialise yourself ([ADR 0069](../adr/0069-merge-and-split-hooks.md)). Without the hooks the copy of a region that ends loses its memory, and the log says so once at start.
- Calls to an instance-scope provider run in a fixed order and give the same answers on any `tick.workers`; a copy that makes more than `tick.max-call-rounds` (default 8) calls in one tick gets the error `call-rounds`.
- Test a region-safe plugin at instance scope and at region scope: different results mean the declaration is wrong.

Config under `[regions]`: `merge-buffer-sections` (1), `split-delay-ticks` (600), `simulation-distance-chunks` (10). Under `[tick]`: `workers` (0, the cores) and `max-call-rounds` (8). See the [config reference](../reference/config.md).

## Replace a plugin while the instance runs

A WebAssembly plugin reloads without a restart. Put the new `.wasm` file in the plugin folder (write it to a temporary name and rename it over the old file, so that the watcher never reads half a file), or edit `orewyn.toml`. A toggle, a permission or a scope change in the config is a reload like a changed file.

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

[Timers](sdk/events.md#timers) stay pending through a reload, unless it disables or removes the plugin or changes its scope.

Read the log:

| Line | Meaning |
|---|---|
| `a change to the plugin files or the config was seen` | A reload set is starting. |
| `reload refused, nothing changed: <why>` | A check failed. Fix the files; the next change starts a new try. |
| `the reload was rolled back and nothing changed: <step>: <why>` | A save, a restore, a migration or the budget failed. |
| `reload applied between two ticks` | Done. `took` is the pause. |
| `the plugin has no state hooks` | The plugin loses its memory state at a reload. |
| `package loaded from the cache, nothing compiled` | The cache was used; the other line, `compiled and cached`, is a cold start. |

Common refusals: a contract that a dependent needs is gone or has a new major version; a permission that the config does not approve; a component with a changed layout and the same version, a lower version, or no migration from the running version; a component that another plugin reads changes version before the reader does; a plugin that the config moves from instance to world scope while it holds instance state.

Native foundations never reload. Changing their toggle applies at the next start, and the log says so.

The cache directory holds native code that the host loads without further checks. Let only the user that runs the instance write to it.

### Write a plugin that reloads

- Export `orewyn:lifecycle/state` (world `stateful-plugin`) to keep memory state. `save` returns entries keyed by `instance`, a world or a section; `restore` receives the entries of the old version, so new code can read an old format. Keep the state small: the pause grows by about 2 ms for each MiB.
- A component defined by the plugin has `version` (default 1) in its manifest. To change its layout, raise the version, list the old versions in `migrates-from`, and export `orewyn:lifecycle/migrate` (world `migrating-plugin`): `migrate(component, from-version, rows, bytes)` returns the same number of rows in the new layout. A plugin that reads the component declares `read-versions` in its query, and must reload in the same set as the owner.
- To drop a component, list it in `dropped-components`. A component that another plugin reads cannot be dropped.
