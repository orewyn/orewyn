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

A plugin lists the permissions it needs in its manifest. The plugin does not start until the config approves every one of them. An unapproved permission is logged, and the plugin stays off.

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
rustup target add wasm32-wasip2   # rust-toolchain.toml does this for you
cargo xtask plugins
```

The command builds each crate of `plugins/` for `wasm32-wasip2` and writes packages to `plugins/target/packages/`. `plugins/example/status` is the example: one package with three plugins that change the version text, the MOTD and favicon, and the player sample of the server list. Copy `loam_example_status.wasm` into the plugin folder and approve `host:players/read` for `example:status/sample` to see all three.

## Write a plugin

0.0.2 has no SDK. A plugin is a Rust `no_std` crate that uses `loam-guest` for its bindings, as `plugins/test/*` do, with a `manifest.toml` that `cargo xtask plugins` adds to the package as the `loam:manifest` section ([ADR 0026](../adr/0026-manifest-in-a-custom-section.md)). Each build supports one world, chosen by a feature of `loam-guest`. The entry point is `init(id)` and `tick(input)`, in `wit/plugin.wit`.
