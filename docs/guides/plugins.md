# Plugins: install, toggle, approve, limit

This guide is for admins and for people who write plugins. It describes what milestone 0.0.2 provides: plugins at instance scope, one event (the server list ping), and test plugins. The design is in [plugins](../design/plugins.md).

## Install a plugin

1. Put the package, a `.wasm` file, in the plugin folder. The default folder is `plugins` next to `loam.toml`. Set `plugins.dir` to change it. A missing folder holds no plugins.
2. Start the instance. It reads the manifest inside each package, logs each plugin that starts, and logs why a plugin does not.

One package can supply many plugins. You do not see files in the config, only plugin IDs.

## Turn plugins on and off

Each plugin ID is a key under `[plugins]` in `loam.toml`. A plugin that has no setting is on. A plugin with no setting follows its nearest parent that has one, and a setting on the plugin itself wins.

```toml
[plugins]
dir = "plugins"
"vanilla:mobs" = false          # turns off vanilla:mobs and all its children
"vanilla:mobs/phantom" = true   # except this child
```

## Approve permissions

A plugin lists the permissions it needs in its manifest. By default `plugins.approve-all-permissions = true` approves every permission a plugin asks for, to keep local testing easy, and the server logs a warning at start ([ADR 0063](../adr/0063-approve-all-permissions-by-default.md)). Set it to `false` and the plugin does not start until the config approves every one of its permissions. An unapproved permission is logged, and the plugin stays off. The approvals below also work with the default; the full example config for the bundled plugins is [examples/example-plugins.toml](../examples/example-plugins.toml).

TOML cannot hold `"a:b" = true` and a table `[plugins."a:b".permissions]` together ([ADR 0027](../adr/0027-plugin-config-tables.md)). To approve permissions, write the plugin key as a table:

```toml
[plugins."example:status/sample"]
enabled = true
permissions = { approved = ["host:players/read"] }
```

Permissions in 0.0.2:

| Permission | Allows |
|---|---|
| `host:log/write` | Writing lines to the instance log. A component that imports the log needs it. |
| `host:players/read` | Reading `host:player/profile` and `host:player/connection` in a query. |
| `host:components/write:<component>` | Writing a component that the plugin does not define. |

## Limits

```toml
[plugin-limits]
soft-deadline-ms = 5        # a call over this is logged
hard-deadline-ms = 20       # a call over this traps (must be under 25)
memory-mib = 64             # for each plugin copy
traps-before-disable = 3    # then the plugin and its hard dependents are turned off
```

A trap costs one status answer: the edge answers with the other plugins' values or the defaults. A player who has joined stays connected. After a trap the plugin gets a new copy, so it loses its memory. When a plugin reaches the trap limit the instance logs an error with the target `loam::alert`.

## What startup refuses

The instance does not start, and names the plugins and the contract, when:

- a package has no valid manifest, or two packages supply one plugin ID;
- a plugin requires a contract that nobody provides, or only at another version;
- the dependency graph has a cycle;
- two plugins provide an exclusive contract;
- two plugins set the same field of an event, or two define the same component.

A plugin that only fails to load (it imports something its manifest does not declare, or its code reads more than the manifest declares) is left out, with its hard dependents, and the instance starts without it.

## Build the test and example plugins

```sh
rustup target add wasm32-wasip2   # once; cargo xtask plugins checks and tells you if it is missing
cargo xtask plugins
```

The command builds each crate of `plugins/` for `wasm32-wasip2` and writes packages to `plugins/target/packages/`. `plugins/example/status` is the example: one package with three plugins that change the version text, the MOTD and favicon, and the player sample of the server list. Copy `loam_example_status.wasm` into the plugin folder and approve `host:players/read` for `example:status/sample` to see all three.

## Write a plugin

0.0.2 and 0.0.3 have no SDK. A plugin is a Rust `no_std` crate that uses `loam-guest` for its bindings, as `plugins/test/*` do, with a `manifest.toml` that `cargo xtask plugins` adds to the package as the `loam:manifest` section ([ADR 0026](../adr/0026-manifest-in-a-custom-section.md)). Each build supports one world, chosen by a feature of `loam-guest`. The entry point is `init(id)`, `start(context)` and `tick(input)`, in `wit/plugin.wit`. `plugins/test/worlds` and `plugins/example/lobby` are examples for world scope.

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
worlds = ["loam:arena", "acme:match-*"]     # an entry can end with *
```

- A plugin at world scope is world-safe: it keeps no state that depends on other worlds. Each copy sees only the events, the query rows and the contract calls of its world. Copies talk through `host:bus/send`.
- `worlds` applies at every scope. An instance-scope plugin with `worlds` gets the events and rows of the listed worlds only. A foundation with no `worlds` runs in all worlds. An extension with none runs in the default world only, and the log says so once.
- A child ID inherits `scope` and `worlds` from its parent. A setting on the child wins.
- Scope is fixed at start. Changing it needs a restart until hot reload (0.0.7).

### Read a scope refusal

The instance does not start, and the message names the plugin, when:

- `scope` is not one the manifest declares: `acme:bedwars is set to scope = "world", but its manifest declares only: instance`;
- `scope = "region"` and the manifest declares only `instance` or `world`: `declares only: world`;
- a region-scope plugin subscribes to an event without a world, such as `loam:status/ping`;
- a world-scope plugin subscribes to `loam:status/ping`, which has no world;
- a world-scope plugin provides a contract with a function that has no handle, so a call cannot find its copy (the message names the function);
- a `worlds` entry without `*` names no persistent world.

### Host contracts for worlds

| Contract | Permission | What it does |
|---|---|---|
| `host:worlds/read` | `host:worlds/read` | `all`, `lookup`, `id`, `kind`, `spawn`, `player-count`, `world-of` |
| `host:worlds/manage` | `host:worlds/manage` | `create` a temporary world, `unload` it, `move-player` |
| `host:players/message` | `host:players/message` | `send` a system message (not chat) to a player |
| `host:bus/send` | `host:bus/send` | `send` bytes to the copy of the same plugin in another world, or `send-region` to the copy in another region of the same world |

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

Config under `[regions]`: `merge-buffer-sections` (1), `split-delay-ticks` (600), `simulation-distance-chunks` (2). Under `[tick]`: `workers` (0, the cores) and `max-call-rounds` (8). See the [config reference](../reference/config.md).
