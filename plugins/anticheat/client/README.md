# Anti-cheat: client checks

Kicks cheat clients that name themselves in their brand or channels, and logs spoofed brands and
impossible client settings. Part of the [orewyn anti-cheat](../README.md), which explains how each
check works and when it is wrong.

| Plugin ID | Runs on | Permissions |
|---|---|---|
| `anticheat:client` | game instance or proxy | `host:log/write`, `host:players/read`, `host:clients/read`, `host:clients/manage`, `host:settings/read` |

## Install

[Install `cargo orewyn`](../../../docs/guides/sdk/getting-started.md) once, then in this folder:

```sh
cargo orewyn build --release
cp target/orewyn/orewyn-anticheat-client.wasm /path/to/instance/plugins/
```

## Configure

The plugin checks the worlds in `worlds`. **Without it, only the default world is checked.**

```toml
[plugins."anticheat:client"]
worlds = ["orewyn:*"]       # every world whose name starts with orewyn:
# scope = "world"         # one copy in each world, in place of one for the instance
# Only needed with `approve-all-permissions = false`.
permissions = { approved = ["host:log/write", "host:players/read", "host:clients/read", "host:clients/manage", "host:settings/read"] }
```

The settings are in `plugins/anticheat.client/config.toml`, which the instance writes with every key
commented out:

```toml
markers = ["myhack"]      # more names to look for in brands and channel namespaces
kick-cheat-clients = true # kick a client that names a cheat client
kick-spoofed = false      # kick a vanilla brand with mod-loader channels
kick-no-brand = false     # kick a client with no brand
kick-bad-settings = false # kick a client with impossible settings
kick-message = "Your client is not allowed on this server."
```

The values shown for the settings are the defaults, except `markers`, which is empty. A key that
is not set, or does not parse, keeps its default. A restart applies a change. A finding that
does not kick is still logged.
