# Configure an instance

An instance reads `orewyn.toml` from the folder it runs in, or the file given with `--config`. The first start writes the file with every key at its default and a comment on each. Every key is optional. The [config reference](../reference/config.md) lists them all; this guide says which to set for what. The [examples](../../examples/) are whole files to copy.

## Who can join

| Key | What it decides |
|---|---|
| `online-mode` | Mojang checks each player. Turn it off only on a machine that nobody else can reach. |
| `white-list` | Only players on the whitelist and operators join. `whitelist on` and `off` change it until the instance stops. |
| `max-players`, `max-connections`, `max-connections-per-address`, `max-logins-per-address-per-minute` | The limits against floods. |
| `forwarding.mode` | `"velocity"` accepts players from a [Velocity proxy](velocity.md) only. |

Operators, bans and the whitelist are vanilla's four JSON files ([commands](commands.md#operators-bans-and-the-whitelist)).

## Worlds

Each persistent world is a table `[worlds."namespace:name"]`, and `worlds.default` names the one that players join. Without any table an instance has one vanilla overworld in `worlds/world`. A table that you write keeps exactly the keys you write, so name its `generator`, `storage`, `lighting` and `physics`. See the [worlds guide](worlds.md).

## Commands

`commands.disabled` turns built-in commands off. `commands.permissions` sets the operator level that a plugin's named permission needs ([commands](commands.md#turn-commands-off-and-change-levels)).

## Plugins

`[plugins]` in `orewyn.toml` says which plugins run, where, and what they may do:

```toml
[plugins]
approve-all-permissions = false

[plugins."acme:warp"]
permissions = { approved = ["host:players/read"] }
```

A plugin's own settings are not in `orewyn.toml`. Each plugin has a folder, `<plugins.dir>/<namespace>.<name>/`, whose `config.toml` holds the values it reads. The plugin's defaults are written there, and a restart applies a change. See the [plugin guide](plugins.md).

## What applies without a restart

With `plugin-reload.enabled`, the instance watches the plugin folder and the config file and applies changes to plugin files, toggles, permissions and scopes between two ticks. Every other key is read at start.

## Keep passwords out of the file

`database.url-env` names an environment variable that holds the database URL, and `OREWYN_FORWARDING_SECRET` wins over the file of the forwarding secret.
