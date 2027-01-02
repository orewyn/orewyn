# Configure an instance

An instance reads `orewyn.toml` from the folder it runs in, or the file given with `--config`. The first start writes the file with every key at its default and a comment on each, unless there is a [`server.properties`](#start-from-a-vanilla-server). Every key is optional. The [config reference](../reference/config.md) lists them all; this guide says which to set for what.

## The version of the file

`config-version` names the version of the config schema that the file is written for. It stays 0 until Orewyn 1.0, and a file without it is version 0. Earlier builds wrote 1 to 3. The instance reads such a file as version 0 and leaves it as it is. A higher number is refused.

Two keys of earlier builds are still read: `worlds.job-share` does nothing (chunks are made beside the ticks, on [`tick.generation-threads`](../reference/config.md) threads), and `enforce-secure-chat` is read as [`chat-signing`](#signed-chat): `false` as `"relay"`, `true` as `"require"`.

## Start from a vanilla server

Start the instance in the folder that holds `server.properties`. It reads the file at each start ([ADR-2818](../adr/ADR-2818-the-config-wins-over-server-properties.md)):

- A value comes from `orewyn.toml`, else from `server.properties`, else from the default. This holds for each key, also when `orewyn.toml` sets the default.
- Without an `orewyn.toml`, the first start writes one that sets only `config-version` and has every other key as a comment. Uncomment a key to set it.
- The log names each property that is applied, that `orewyn.toml` hides, and that is not applied, with why. It never shows a value.
- The start takes no world from the file: not `level-name`, `level-seed`, `level-type`, `generator-settings`, `generate-structures`, `difficulty` or `hardcore`. Name a world table, or use `orewyn import`.
- `management.secret` or `management.secret-file` in `orewyn.toml` wins over the secret of the file.
- RCON, Query and the management protocol listen on localhost until `orewyn.toml` sets `bind`.
- Orewyn never writes the file. An edit waits for the next start.
- On Unix the start warns when other users can read a file whose password or secret is used.
- Only an instance with `mode = "standalone"` reads it.

### Import it, with its worlds

`orewyn import` writes an `orewyn.toml` from the folder once, with the vanilla worlds:

```sh
orewyn import /srv/vanilla --config orewyn/orewyn.toml
```

The command reads the folder of a vanilla server and writes a config (`orewyn.toml` in the current folder without `--config`). Start the instance in the folder of that file.

- The values of `server.properties` become keys. The command prints each property that it did not carry over, or carried with a change, and why.
- `ops.json`, `whitelist.json`, `banned-players.json`, `banned-ips.json` and `eula.txt` are copied next to the config, as they are. Orewyn never writes `eula=true` itself.
- The overworld, the Nether and the End become the worlds `orewyn:world`, `orewyn:world_nether` and `orewyn:world_the_end`. They stay in the vanilla folder, and the instance saves into them: copy the server folder first to keep it for vanilla, and import the copy.
- RCON, Query and the management protocol listen on localhost only, also where vanilla listened on every address. The command prints which key opens them.
- The management protocol is carried only with TLS off, since Orewyn reads PEM files and not a Java keystore. Set [TLS](operations.md#management-protocol) up before you open it.

The command changes nothing in the vanilla folder and overwrites no file. The start and the command turn properties into keys the same way, but for the worlds.

## Compression of region files

`worlds.region-file-compression` (vanilla: `region-file-compression`, default `"deflate"`) says how chunks are stored in the region files of `vanilla:anvil` worlds:

```toml
[worlds]
region-file-compression = "lz4"
```

`"lz4"` takes less processor time and more disk space than `"deflate"`, and `"none"` stores chunks as they are. The key applies to what is written from then on. A chunk that is already stored keeps its compression until it changes, and the instance reads all of them, so you do not convert a world. `linear:storage` always compresses its terrain with zstd; its entity and point of interest files follow the key. `orewyn import` carries the property over.

## Chains of neighbour updates

A change of a block updates its neighbours, and each of those can cause more. `worlds.max-chained-neighbor-updates` (default `1000000`, as vanilla) cuts such a chain: the updates that are left are dropped, and the log says `a chain of neighbour updates was cut`. `0` turns the limit off. A circuit that feeds itself then holds the tick until [`max-tick-time-ms`](../reference/config.md) ends the process.

`orewyn import` and a start beside [`server.properties`](#start-from-a-vanilla-server) read vanilla's `max-chained-neighbor-updates`: a negative number becomes `0`, and `0` becomes `1`.

## Who can join

| Key | What it decides |
|---|---|
| `online-mode` | Mojang checks each player. Turn it off only on a machine that nobody else can reach. |
| `prevent-proxy-connections` | As vanilla's property: Mojang refuses a player who joins the instance from another IP address than the one they joined Mojang from. Off by default, because it also shuts out honest players behind a VPN, or with IPv4 to Mojang and IPv6 or a LAN address to the instance. |
| `white-list` | Only players on the whitelist and operators join. `whitelist on` and `off` change it until the instance stops. |
| `enforce-whitelist` | While the whitelist is on, a player who is not on it is kicked as soon as the list or the setting changes. As in vanilla, this kicks operators who are not on the list too. |
| `max-players`, `max-connections`, `max-connections-per-address`, `max-logins-per-address-per-minute` | The limits against floods. |
| `proxy-protocol-trusted` | The load balancers in front of the game port, so that players keep their own address ([clusters](clusters.md#a-load-balancer)). |

Operators, bans and the whitelist are vanilla's four JSON files ([commands](commands.md#operators-bans-and-the-whitelist)).

## Signed chat

`chat-signing` says what the instance does with the signatures of chat.

| Value | What it does |
|---|---|
| `"require"`, the default | A player without a valid key cannot chat, while the instance is in online mode and Mojang's public keys can be read. Otherwise it acts as `"relay"`. |
| `"relay"` | Signatures are relayed, and players without a key can chat. |
| `"off"` | Every line is sent unsigned, as a system message. |

The message of a command such as `/msg`, `/say` and `/me` is signed as chat is. With `"require"`, a command with a message argument and no valid signature does not run.

`orewyn import` reads vanilla's `enforce-secure-profile`: `true` becomes `"require"`, `false` becomes `"relay"`.

## The server list and idle players

The server list names up to 12 of the players online. A player who turned off "Allow Server Listings" shows as `Anonymous Player`. `hide-online-players = true` names nobody and keeps the count, and `enable-status = false` leaves pings unanswered.

`player-idle-timeout` kicks a player after that many minutes without an action; `0`, the default, never does. Moving, chat, commands and using items, blocks, entities or menus are actions. Turning the head is not. The command [`setidletimeout`](commands.md#built-in-commands) changes it until the instance stops.

## Spam

`chat-spam-threshold-seconds` and `command-spam-threshold-seconds`, both `10` by default, disconnect a player who chats or runs commands too fast. Each message or command counts as one second, and the count falls in real time. A player is disconnected when the count reaches the key: with `10`, at the tenth message sent at once. `0` turns that limit off, and `max-packets-per-second` still holds. Operators are never disconnected. In a [cluster](clusters.md), set the keys on the proxy.

## Game mode, spawn and flight

`gamemode` (default `survival`) is the mode of a player who joins for the first time, in a world whose table sets no `game-mode`. A player who comes back keeps the mode it left with, unless `force-gamemode = true` gives the mode at every join. The command [`defaultgamemode`](commands.md#built-in-commands) and the SDK's `ctx.set_default_game_mode` change `gamemode`, and the save of the default world keeps that mode in `data/orewyn/default_game_mode.dat`. After a restart it replaces the `gamemode` of the config. To go back to the config, stop the instance and delete the file. The mode is kept over a restart when the default world is stored in a folder (`vanilla:anvil` or `linear:storage`). Without that, or with a `read-only` world, it lasts until the instance stops. An instance that used worlds without `game-mode` as spectator worlds sets `gamemode = "spectator"`.

`spawn-protection` (default 16) keeps everyone but operators (or players with [`orewyn:spawn-protection.bypass`](commands.md#the-rights-of-operators)) from breaking, placing and using blocks within that many blocks of the spawn point of an overworld. As vanilla, it does nothing while the operator list is empty.

With `allow-flight = false`, the default, a survival or adventure player who stays in the air for more than 4 seconds without being able to fly is kicked. So is a player who holds the boat or the mount that they steer in the air, also in creative mode; a boat gets 8 seconds ([riding](../design/riding.md#floating)). Only a world with physics checks this.

## What ticks, and saves

`pause-when-empty-seconds` (default 60) stops time, blocks, mobs and drops after that long with nobody online; chunks still load and plugin systems still run. `regions.simulation-distance-chunks` (default 10) is vanilla's `simulation-distance`, how far from a player the world ticks. `entity-broadcast-range-percentage` (default 100) shows entities nearer or farther away.

## Change settings while the instance runs

These keys can change without a restart: edit the [config file](#what-applies-without-a-restart), or use the method or command below. A change by a method or command lasts until the instance stops or the key changes in the file; the config file is not written. A [saved default game mode](#game-mode-spawn-and-flight) also replaces `gamemode` after a restart.

| Key | How to change it |
|---|---|
| `motd` | `serversettings/motd/set` |
| `max-players` | `serversettings/max_players/set` |
| `allow-transfers` | `serversettings/accept_transfers/set` |
| `white-list` | `whitelist on` and `off`, or `serversettings/use_allowlist/set` |
| `enforce-whitelist` | `serversettings/enforce_allowlist/set` |
| `enable-status` | `serversettings/status_replies/set` |
| `hide-online-players` | `serversettings/hide_online_players/set` |
| `player-idle-timeout` | `serversettings/player_idle_timeout/set` |
| `op-permission-level` | `serversettings/operator_user_permission_level/set` |
| `worlds.view-distance` | `serversettings/view_distance/set` |
| `regions.simulation-distance-chunks` | `serversettings/simulation_distance/set` |
| `gamemode` | `serversettings/game_mode/set` |
| `force-gamemode` | `serversettings/force_game_mode/set` |
| `spawn-protection` | `serversettings/spawn_protection_radius/set` |
| `allow-flight` | `serversettings/allow_flight/set` |
| `pause-when-empty-seconds` | `serversettings/pause_when_empty_seconds/set` |
| `entity-broadcast-range-percentage` | `serversettings/entity_broadcast_range/set` |
| `difficulty` of the worlds | `serversettings/difficulty/set` |
| none: worlds are saved | `serversettings/autosave/set` |

The `serversettings` methods are those of the [management protocol](operations.md#management-protocol). On a game instance, `motd`, `allow-transfers`, `enable-status`, `hide-online-players`, `player-idle-timeout` and `worlds.view-distance` cannot be changed this way or from the file.

`worlds.view-distance` is the distance of every player. A client that sets a shorter one in its options gets that many chunks. A plugin can give one player a shorter or longer one ([the guide](sdk/data.md#view-distance)), up to `plugin-limits.view-distance`, which is 16 by default. Raise it only for a plugin that needs more: a view distance of `n` loads (2n+1)² chunks for a player.

## Links, the code of conduct and the resource pack

```toml
[join]
server-links = { bug-report = "https://example.com/bugs", "Our Discord" = "https://example.com/chat" }
enable-code-of-conduct = true
```

The links show in the pause menu. The labels `bug-report`, `community-guidelines`, `support`, `status`, `feedback`, `community`, `website`, `forums`, `news` and `announcements` are shown in the player's language; any other label is shown as written. A plugin can show [other links to one player or everyone](plugins.md) while they play.

With the code of conduct on, write it as plain text in `codeofconduct/<language>.txt`, such as `en_us.txt` and `de_de.txt` (`join.code-of-conduct-dir` names the folder). A player gets the text of their language, else `en_us`, else the first file, and is let in after they accept it. They have `join.code-of-conduct-timeout-ms` to do so. Restart after a change to the files.

To offer every player a resource pack, name where the client downloads it and the SHA-1 of the file (`sha1sum pack.zip`):

```toml
[join.resource-pack]
url = "https://example.com/pack.zip"
sha1 = "0123456789abcdef0123456789abcdef01234567"
prompt = "Our blocks and sounds"
required = true
```

The URL must be `https`. A player is asked before they play and is let in once their client has loaded the pack, has failed to, or has declined an optional one; with `required`, declining disconnects. They have `join.resource-pack.timeout-ms` for all of it. The instance does not host the file. These are vanilla's `resource-pack`, `resource-pack-sha1`, `resource-pack-id` (`id`), `resource-pack-prompt` (plain text here) and `require-resource-pack`.

## Worlds

Each persistent world is a table `[worlds."namespace:name"]`, and `worlds.default` names the one that players join. Without any table an instance has one flat world in `worlds/world`. A table that you write keeps exactly the keys you write, so name its `generator`, `storage`, `lighting` and `physics`. See the [worlds guide](worlds.md).

## Commands

`function-permission-level` sets [the operator level of data pack functions](commands.md#the-operator-level-of-functions). `commands.disabled` [turns commands off](commands.md#turn-a-command-off), also those of plugins. `commands.permissions` sets the operator level that the [permission of a command](commands.md#permissions-of-single-players) needs, built-in or of a plugin, or that a [right of operators](commands.md#the-rights-of-operators) needs ([commands](commands.md#turn-commands-off-and-change-levels)).

## Plugins

`[plugins]` in `orewyn.toml` says which plugins run, where, and what they may do:

```toml
[plugins]
approve-all-permissions = false

[plugins."acme:warp"]
permissions = { approved = ["host:players/read"] }
```

The same table [turns off parts of vanilla survival](plugins.md#turn-off-parts-of-vanilla-survival), such as `"vanilla:redstone" = false`, for an instance that runs no survival game.

A plugin's own settings are not in `orewyn.toml`. Each plugin has a folder, `<plugins.dir>/<namespace>.<name>/`, whose `config.toml` holds the values it reads. The plugin's defaults are written there, and a change reaches the plugin with no restart. See the [plugin guide](plugins.md).

## What applies without a restart

With `plugin-reload.enabled` (the default), the instance watches the plugin folder and the config file. A change applies within seconds, with no restart:

- plugin files, toggles and permissions, between two ticks;
- the keys in [Change settings while the instance runs](#change-settings-while-the-instance-runs);
- `log.level` and the `log-level` of a plugin.

The log names each key that was applied, and each changed key that needs a restart. Every other key is read at start, and so are the switches of the [parts of vanilla survival](plugins.md#turn-off-parts-of-vanilla-survival), `online-mode`, and `hosts`, `private-hosts` and `database` of a plugin.

A value that a command, the management protocol or a plugin set stays until its key changes in the file. A file that does not parse or holds a wrong value changes nothing, and the log says why. A `difficulty` that you remove from a world leaves the world as it is. A proxy and a service instance read their whole file at start.

## Keep passwords out of the file

`database.url-env` names an environment variable that holds the database URL, and `OREWYN_FORWARDING_SECRET` wins over the file of the forwarding secret.
