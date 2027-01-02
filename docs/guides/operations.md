# Operations guide

How to watch, control and diagnose one instance. All network tools are off by default and, when on, listen on `127.0.0.1`. The keys are in the [config reference](../reference/config.md).

## Console

The terminal that runs the instance is a console at operator level 4. It takes the [commands](commands.md), with or without the `/`.

- Tab completes command names, fixed words and player names, as far as the client's Tab does. It also runs the [commands of plugins](commands.md#commands-of-plugins), except those that need a player.
- Up and Down bring back earlier lines. The history lasts until the instance stops and is never written to disk.
- The log prints above the prompt.
- Ctrl-C stops the instance. Ctrl-D ends the console and the instance runs on.

When standard input or output is a pipe or a file, or the terminal cannot be drawn on (`TERM=dumb`), each line of standard input is a command, without history or completion.

## Logs

The log is [logfmt](https://brandur.org/logfmt): one line for each event, made of `key=value` pairs. `time` is UTC, `level` is `error`, `warn`, `info`, `debug` or `trace`, `target` is the part of Orewyn that speaks, and `msg` says what happened. The attributes that follow say to whom or what, and have the same names wherever they occur ([list](../reference/telemetry.md)). A value with spaces is quoted, and a line break in a value is written `\n`.

```text
time=2026-12-25T18:03:11.204511Z level=info target=orewyn_edge::driver msg="logged in" user.name=Alex user.id=… network.peer.address=<ip>
time=2026-12-25T18:03:42.918220Z level=warn target=orewyn::kernel::weather msg="the weather was not saved" minecraft.world.id=orewyn:world exception.message="No space left on device (os error 28)"
```

So `grep 'plugin.id=acme:arena'` finds all that concerns one plugin, and `level=error` all that needs you. Tools such as Loki (`| logfmt`), Vector and `lnav` read the format as it is.

On a terminal the level and the keys have colours. `log.color = "always"` keeps them in a pipe, `"never"` drops them, as does the variable `NO_COLOR`. The files have none.

The log goes to standard output and to `logs/latest.log` (`log.dir`; empty writes no file). Before `latest.log` grows over `log.max-size-kib` (10240), and at the first line of a new day, it is renamed to `YYYY-MM-DD-N.log`; `N` counts up within a day, and days are UTC. The oldest rotated files over `log.max-files` (30) are deleted, so the directory holds about `max-size-kib` × (`max-files` + 1) at most. Other files in it are left alone. A restart goes on with `latest.log`.

A thread of its own writes the log, so a slow disk or terminal does not slow the game. If it cannot keep up, lines of `info` and below are dropped, and a warning says how many (`minecraft.operation.dropped`). Warnings and errors are never dropped. A stop, a crash and the watchdog write out the lines that still wait. A process that is killed loses them.

```toml
[log]
level = "info" # off, error, warn, info, debug or trace
# color = "auto" # auto, always or never
# player-addresses = false

[plugins."acme:arena"]
log-level = "warn" # this plugin only, and the IDs under it
```

`log-level` is for the lines a plugin writes itself, and can be quieter or louder than `log.level`. `RUST_LOG` (a list such as `info,orewyn_net=debug`) wins over `log.level`, not over `log-level`. An edit of `log.level` or `log-level` [applies without a restart](configure.md#what-applies-without-a-restart); the other keys of `[log]` are read at start. `upgrade`, `replay`, `convert` and `--check-plugins` write no files. Two instances that run at once need two directories. If the directory cannot be written, the instance warns and runs with standard output only.

## Files with secrets

On Unix, the `orewyn.toml` that a start or `orewyn import` creates has mode 0600, and a new log file has mode 0640. Orewyn does not change the mode of a file that exists. Files that you make yourself take your umask.

A start warns when every user of the machine can read a file that holds a secret: `orewyn.toml` with a password or secret in it, `forwarding.secret-file`, `management.secret-file`, `management.tls-key` and the key of the instance's [cluster certificate](clusters.md). Run `chmod 600 <file>`. A file that the group can read gives no warning. A start of a cluster instance also warns when `ca.key` is in its certificate folder: move it off the instance.

## Metrics

`metrics.enabled` serves the [metrics](../reference/metrics.md) to Prometheus, and `otlp.metrics` pushes them to an OpenTelemetry collector. Both are off by default. The [telemetry guide](telemetry.md) says how to set them up and what to watch.

`--metrics-out <file>` writes one JSON line each second, with the time of each tick. A build with `--features metrics` also counts allocations and [times each step of the ticks](benchmarks.md#the-steps-of-a-tick); without it, `steps_ns` is empty.

## Health checks

An orchestrator or a load balancer can ask an instance how it is. The listener is off by default:

```toml
[health]
enabled = true
# bind = "127.0.0.1"
# port = 9226
# hung-after-ms = 15000
```

Each path answers 200 with `ok`, or 503 with a short reason:

| Path | 503 when |
|---|---|
| `GET /live` | a tick has run longer than `hung-after-ms` (`tick hung`), or the tick loop has ended after a panic (`tick loop ended`) |
| `GET /ready` | the instance starts (`starting`) or stops (`stopping`), or its tick is hung. A proxy has no linked game instance that takes players (`no game instance`). The storage of a service instance does not answer (`storage does not answer`) |

Restart an instance that fails `/live`. Send no players to one that fails `/ready`. A start that loads large worlds is alive and not ready for as long as it takes.

The answers name no player, address, plugin or version. There is no password: keep the listener on localhost or behind a firewall. On a loopback address, it refuses a request whose `Host` names another machine.

To let a kubelet or a load balancer on another machine ask, set `bind` to an address that it reaches. In Kubernetes:

```yaml
livenessProbe:
  httpGet: { path: /live, port: 9226 }
readinessProbe:
  httpGet: { path: /ready, port: 9226 }
```

## Plugin profiler

`profiler start` measures what each plugin costs until `profiler stop`, which prints one line for each plugin, the one that took the most time first. Both need operator level 4 and work from the console and [RCON](#rcon).

```text
plugin            time ms   avg ms   max ms   calls memory KiB traps
acme:arena         84.120    0.421    6.004     200       4096     0
acme:greeter        1.310    0.007    0.020     200       1152     0
```

| Column | Means |
|---|---|
| `time ms`, `avg ms`, `max ms` | Wall-clock time of the plugin's tick calls (events, queries and timers): in all, for one call, and the longest |
| `calls` | Those calls |
| `memory KiB` | Linear memory that the plugin's live copies hold at the stop; 0 for a native plugin |
| `traps` | Traps between the start and the stop |

A call to another plugin's contract counts as time of the caller. Saves and calls from outside the tick loop, such as a world generator's, are not timed, and the spare copies of a world generator are not in its memory. A player who runs `profiler stop` is told that the report is in the instance log. A run is kept in memory only and ends with the instance. A panel starts and stops the same run with `orewyn:profiler/start` and `/stop` of the [management protocol](#management-protocol).

## Failing saves and a full disk

A save that fails is logged and tried again; the chunks stay in memory until they are saved. Operators of level 3 or higher get vanilla's low disk space warning when a save of chunks, player data, the time or the world border fails, and when a disk with a saved world has less than 64 MiB left. It comes at most once a minute. The log says which save failed and why.

Watch `minecraft_save_failures_total` and `minecraft_storage_available_bytes` in the [metrics](../reference/metrics.md), and alert well before 64 MiB.

If something is still not saved after the last try of a stop, the log ends with a `not saved:` line that lists it, and the process exits with status 1. Free space or repair the permissions before you start the instance again: what was listed is lost.

## RCON

```toml
[rcon]
enabled = true
password = "a long random password"
# bind = "127.0.0.1"
# port = 25575
```

Any vanilla RCON client works, for example `mcrcon -H 127.0.0.1 -P 25575 -p <password> list`. It runs the [commands](commands.md) at operator level 4, as standard input does, those of [plugins](commands.md#commands-of-plugins) included.

The password has at least 8 characters, or the instance does not start. Whoever has the password has every command, such as `op` and `stop`. RCON is not encrypted. Keep it on localhost, or reach it through an SSH tunnel. With `rcon.bind` on another address, the instance logs a warning at start. Five wrong passwords from one address refuse that address for five minutes (an IPv6 `/64` counts as one address). Loopback, and so an SSH tunnel, is never refused: after five wrong passwords, each further wrong one is answered later, up to 8 seconds, and the right one is answered at once. RCON has 16 connections at once, and one address has at most 4 of them that have not sent the password yet; one more is closed. All clients behind one SSH tunnel or proxy share these 4. The config file holds the password: let only the instance's user read it.

## Query

```toml
[query]
enabled = true
# bind = "127.0.0.1"
# port = 0    # 0 is the port of the game
```

Server lists and monitoring tools read the instance with the vanilla [Query protocol](https://minecraft.wiki/w/Query) over UDP: the MOTD, the default world, the game port, the version, and the players online with their names. The plugin list is empty. It has no password: **anyone who can reach the port can ask.** To open it to other machines, set `bind = "0.0.0.0"` and open the UDP port in the firewall.

One address is answered at most 20 times a second, and a challenge token is good for 30 seconds or less ([ADR-0254](../adr/ADR-0254-the-query-listener.md)). The answer takes the MOTD from `motd`, or from what the [management protocol](#management-protocol) set; what a plugin changes in the server list does not show here.

## Management protocol

The [Minecraft Server Management Protocol](https://minecraft.wiki/w/Minecraft_Server_Management_Protocol) of vanilla: JSON-RPC 2.0 over WebSocket, for panels and tools. It is off by default.

```toml
[management]
enabled = true
tls-certificate = "management.crt"
tls-key = "management.key"
secret-file = "management.secret"
# bind = "127.0.0.1"
# port = 25585
# allowed-origins = ["https://panel.example"]
# status-heartbeat-interval = 0
```

Make a secret of 40 letters and digits, and a certificate for the name that clients use. A self-signed one for this machine:

```sh
tr -dc 'A-Za-z0-9' < /dev/urandom | head -c 40 > management.secret
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 365 \
  -subj /CN=localhost -addext subjectAltName=DNS:localhost,IP:127.0.0.1 \
  -keyout management.key -out management.crt
chmod 600 management.secret management.key
```

The secret comes from `OREWYN_MANAGEMENT_SECRET`, `management.secret` or `management.secret-file`, in that order, and the instance does not start without one. Orewyn never writes it for you. To use a PKCS12 keystore of a vanilla server, export it with `openssl pkcs12 -in keystore.p12 -clcerts -nokeys -out management.crt` and `openssl pkcs12 -in keystore.p12 -nocerts -noenc -out management.key`.

With `management.tls = false`, whoever is on the path reads the secret. Then keep `management.bind` on localhost, or end TLS in a proxy on the same machine. With `management.bind` on another address, the instance logs a warning at start.

A client sends `Authorization: Bearer <secret>`. A browser cannot set that header, so it sends `Sec-WebSocket-Protocol: minecraft-v1,<secret>`, and its `Origin` must be in `allowed-origins`. As in vanilla, an empty list lets no browser in, and a bearer client's `Origin` is not checked.

These methods are served; `rpc.discover` returns their schema and that of the notifications:

| Method | What it does |
|---|---|
| `minecraft:server/status` | Returns `started`, the players online and the version |
| `minecraft:server/save` | Saves the worlds and the players as a stop does; `false` if something was not saved |
| `minecraft:server/stop` | Stops the instance, as the `stop` command does |
| `minecraft:server/system_message` | Shows a `literal` or `translatable` message in the chat, or above the hotbar with `overlay`, to all players or to those in `receivingPlayers` |
| `minecraft:serversettings/status_heartbeat_interval` | Reads the seconds between two status heartbeats; `/set` changes them until the instance stops |
| `minecraft:serversettings/motd` | Reads the message of the day; `/set` changes it (at most 4096 bytes) |
| `minecraft:serversettings/max_players` | Reads the player limit; `/set` changes it (0 to 2147483647) |
| `minecraft:serversettings/use_allowlist` | Reads whether the whitelist is on; `/set` turns it on or off |
| `minecraft:serversettings/accept_transfers` | Reads whether transferred players are accepted; `/set` changes it |
| `minecraft:serversettings/enforce_allowlist` | Reads whether players off the whitelist are kicked at once; `/set` changes it |
| `minecraft:serversettings/status_replies` | Reads whether server list pings are answered; `/set` changes it |
| `minecraft:serversettings/hide_online_players` | Reads whether the server list names nobody; `/set` changes it |
| `minecraft:serversettings/player_idle_timeout` | Reads the idle time before a kick, in minutes; `/set` changes it (0 is never) |
| `minecraft:serversettings/operator_user_permission_level` | Reads the level that `op` gives; `/set` changes it (0 to 4) |
| `minecraft:serversettings/view_distance` | Reads the view distance in chunks; `/set` changes it (2 to 32), also for players online |
| `minecraft:serversettings/simulation_distance` | Reads how far from a player the world ticks; `/set` changes it (2 to 32 chunks) |
| `minecraft:serversettings/game_mode` | Reads the mode of new players; `/set` changes it |
| `minecraft:serversettings/force_game_mode` | Reads whether every join gives that mode; `/set` changes it |
| `minecraft:serversettings/spawn_protection_radius` | Reads the protected blocks around the spawn; `/set` changes them (0 is none) |
| `minecraft:serversettings/allow_flight` | Reads whether floating players may stay; `/set` changes it |
| `minecraft:serversettings/pause_when_empty_seconds` | Reads the empty time before the worlds stand still; `/set` changes it (0 is never) |
| `minecraft:serversettings/entity_broadcast_range` | Reads how far entities are shown, in percent; `/set` changes it (10 to 1000) |
| `minecraft:serversettings/difficulty` | Reads the difficulty of the default world; `/set` gives every world the difficulty and saves it |
| `minecraft:serversettings/autosave` | Reads whether worlds are saved between ticks; `/set` changes it. The commands `save-off` and `save-on` change it too. A stop, `/save-all` and the unload of a chunk still save |
| `minecraft:gamerules` | Lists the game rules with their types and values |
| `minecraft:gamerules/update` | Changes one game rule and returns it |
| `minecraft:players` | Lists the players online |
| `minecraft:players/kick` | Disconnects players, with a `literal` or `translatable` message |
| `minecraft:allowlist` | The whitelist: get, and `/set`, `/add`, `/remove`, `/clear` |
| `minecraft:operators` | The operators, with `permissionLevel` (0 to 4) and `bypassesPlayerLimit`: the same verbs |
| `minecraft:bans` | Banned players, with `reason`, `source` and `expires`: the same verbs |
| `minecraft:ip_bans` | Banned addresses: the same verbs; `/add` also takes a player online for their address |

Each list method returns the list after the change. A change holds for the next login and is written to the vanilla list file, as when a command makes it. A ban of a player online, or of their address, disconnects them. `expires` is an ISO 8601 instant such as `2027-01-01T00:00:00Z`; without it a ban lasts until it is lifted.

A connected client gets `minecraft:notification/players/joined` and `/left`, and `/added` and `/removed` under `allowlist`, `operators`, `bans` and `ip_bans`, whether a command, RCON or a management client made the change. It gets `minecraft:notification/gamerules/updated` when a game rule of the default world changes. It also gets these under `minecraft:notification/server/`:

| Notification | When |
|---|---|
| `started` | The instance has started |
| `stopping` | The instance stops; it is followed by `saving`, `saved` and then the end of the connection |
| `saving`, `saved` | Around the periodic save of worlds and players, `server/save` and the save of a stop |
| `activity` | A player tried to log in; at most once every 30 seconds |
| `status` | Every `management.status-heartbeat-interval` seconds, with what `server/status` answers; never at 0, the default |

Orewyn has its own methods, which vanilla does not, in the namespace `orewyn:`. The name without it is not accepted.

| Method | What it does |
|---|---|
| `orewyn:plugins` | Lists each plugin by ID with its `version`, its `state` (`on`, `off` or `paused`), the `reason` when it is not on, and the `permissions` that wait for approval |
| `orewyn:log/subscribe` | Sends the log from now on. The parameter `filter` has the lowest `level` (`error`, `warn`, `info`, `debug` or `trace`) and, if you want one plugin only, `plugin`, its ID. A second call replaces the first |
| `orewyn:log/unsubscribe` | Stops it; `false` if the client did not follow the log |
| `orewyn:worlds` | Lists each loaded world by `id` with its `dimension` type (`null` without chunks), `players`, `loadedChunks`, `time` (`game` and `day` ticks), `weather` (`clear`, `rain` or `thunder`, as players see it) and `difficulty` |
| `orewyn:worlds/gamerules` | Takes a world ID as `world`. Lists the game rules of that world |
| `orewyn:worlds/gamerules/update` | Takes `gamerule`, with `world`, `key` and `value`. Changes the rule in that world and in the worlds that share its save, and returns it |
| `orewyn:backups` | Returns `available` (whether the instance makes [backups](worlds.md#back-up-and-restore)), `running`, `last` (the `name` of the last backup that ended, or why it `failed`; left out before the first) and `names`, the complete backups, the oldest first |
| `orewyn:backups/start` | Starts a backup and returns `true`. It is refused with the reason while one runs, when nothing is saved and when the instance makes no backups |
| `orewyn:pregeneration` | Lists the [pre-generation](worlds.md#generate-a-world-ahead-of-its-players) runs by `world`, with the chunks `done`, the `total`, the chunks `missing` because they could not be made, and whether the run is `paused` |
| `orewyn:pregeneration/start` | Starts a run. The parameter `run` has the `world` ID and one of: `radius` (around the spawn), `radius` with `x` and `z` (around a column), or `border: true` |
| `orewyn:pregeneration/pause`, `/resume`, `/cancel` | Steers the run of the `world` in the parameter |

Each `orewyn:pregeneration` method answers with the list of runs after it. An unknown world, a world that is not saved, a radius outside 1 to 1,000,000 blocks and a second run of a world are refused, and the error says why. `orewyn:notification/pregeneration/progress` carries a run as the list does, at most once every 5 seconds for each run, and when the instance pauses a run. `orewyn:notification/pregeneration/ended` carries the `run` and `cancelled`, whether a command, a plugin or a client started or cancelled it.
| `orewyn:profiler` | Says whether a run of the [plugin profiler](#plugin-profiler) is on |
| `orewyn:profiler/start` | Starts a run; refused when one is on |
| `orewyn:profiler/stop` | Ends the run, refused when none is on, and returns its `ticks` and for each plugin in `plugins` its `id`, `totalMicros`, `longestMicros`, `calls`, `memoryBytes` and `traps` |

`orewyn:notification/plugins/changed` comes when a plugin is turned on or off, reloaded, paused or resumed, and when a reload is refused. Its parameter has `plugins`, each one that changed as `orewyn:plugins` lists it, and `refused`, the reason of a refused reload. A reason has no secrets and no addresses; for a config file that does not parse, the log says more.

Each line of a followed log is an `orewyn:notification/log/line` with `time`, `level`, `target`, `message` and `attributes`:

```json
{"jsonrpc":"2.0","method":"orewyn:notification/log/line","params":[{"time":"2027-01-02T07:07:10.238938Z","level":"info","target":"orewyn::plugin","message":"arena ready","attributes":{"plugin.id":"acme:arena"}}]}
```

- You get the lines that the [log](#logs-and-crash-reports) takes: `log.level`, `log-level` and `RUST_LOG` decide what is there, and `level` only narrows it. Secrets and addresses are removed as in the log files.
- `plugin` keeps the lines whose `plugin.id` is that ID or below it, also lines that the instance writes about the plugin.
- If you read too slowly, lines are left out and `orewyn:notification/log/dropped` says how many. A client that takes nothing for 10 seconds is disconnected.
- A message or attribute longer than 4096 bytes is cut. The libraries' own lines about management connections are not sent.

You can follow the log before the instance has started.

`orewyn:notification/worlds/gamerules/updated` comes when a game rule changes in any world, whether a command, a plugin or a management client changed it. Its parameter has `worlds`, the loaded worlds that share the rule, and `gamerule`.
`orewyn:notification/backups/started` comes when a backup starts, and `/ended` when it ends, also for a scheduled one. The parameter of `/ended` is what `last` holds: `name`, or `failed`. A backup that cannot start, because nothing is saved or the schedule or a plugin found it so, gets only `/ended` with `failed`, or nothing for a schedule.

As in vanilla, the listener opens before the worlds load. Until the instance has started, `server/status` answers `started: false`, `rpc.discover` answers, and every other method is refused with `Invalid Request`.

Differences from vanilla:

- `player_idle_timeout` counts in minutes, as `player-idle-timeout` does. Vanilla 26.4.1 does the same, though its own description says seconds.
- `allowlist/clear` kicks under `enforce-whitelist` too; vanilla kicks after `/set` and `/remove` only.
- `server/save` answers when everything is written, with or without `flush`, and answers `false` if something was not. The game goes on meanwhile; during a backup the answer can take minutes.
- `server/system_message` refuses a `receivingPlayers` that is not a list of players, where vanilla sends to everyone, and a text of more than 32767 bytes.
- `activity` is sent for logins in offline mode and behind a proxy too.
- Changed settings and a new heartbeat interval are not written to `server.properties` or the config file: they last until the instance stops.
- `minecraft:gamerules`, `/update` and `minecraft:notification/gamerules/updated` mean the default world (`worlds.default`) and the worlds that share its save. The rules of other saves are read and changed with `orewyn:worlds/gamerules`. Experimental rules are not listed.
- On a game instance (`mode = "game"`), `motd`, `accept_transfers`, `status_replies`, `hide_online_players`, `player_idle_timeout` and `view_distance` are not served and `rpc.discover` leaves them out: the proxy holds the server list and the players' views. `max_players` there changes the limit that a login is checked against, not the count that the proxy shows.
- `minecraft:notification/world/upgrade_started`, `/upgrade_progress`, `/upgrade_finished` and `/upgrade_failed` are not sent: Orewyn upgrades a chunk as it opens, and `orewyn upgrade` runs with the instance stopped.
- A player is found by `id`, else by `name`: among the players online, then in the lists, then, with `online-mode = false`, from the name. Mojang is not asked, so an entry that none of these know is left out ([#426](https://github.com/orewyn/orewyn/issues/426)).
- Adding an entry that is already there sends no notification.

`minecraft:` may be left out, and errors are those of vanilla. A message has at most 64 KiB, a batch at most 64 requests, and at most 16 clients connect at once. A client that sends nothing for 90 seconds, not even the pong to a ping, is disconnected. Five wrong secrets from one address refuse that address for five minutes (an IPv6 `/64` counts as one address). Loopback is never refused. One address has at most 8 connections at once that have not shown the secret yet, and one more is closed; all clients behind one reverse proxy share these 8. Whoever has the secret manages the instance: keep the listener on localhost or behind a firewall.

## HTTP of plugins

`[http]` is the listener that hands requests to plugins: [Serve HTTP](plugins.md#serve-http).

## Crash reports

A panic writes a text report to `crash-reports/` (`crash-report-dir`): the version, the panic and its backtrace, the plugins, and the config with secrets and plugin settings hidden. With `replay.record = true` or `--record`, a copy of the recording is next to it, with player addresses removed; [run it again](replay.md) to see the last ticks. Read a report before you send it: player names and UUIDs are in the replay.

## A hung or crashed tick

An instance that no longer ticks ends with status 1, so that a [service manager restarts it](#restart-policy):

- One tick that runs longer than `max-tick-time-ms` (60000, as vanilla's `max-tick-time`; at least 1000; 0 turns the limit off) writes a crash report. Nothing that only the tick holds is saved, so changes since the last save are lost.
- A panic of the kernel thread writes a crash report, then saves as a stop does, also with the limit off. The tick that panicked may be half saved.

A panic elsewhere, such as in one connection, writes a report and leaves the process running. A proxy does not tick and has no such limit.

## Restart policy

Let systemd or your container runtime start a stopped instance again. The signals and exit statuses are the same in every `mode`:

| The process | Ends with |
|---|---|
| gets `SIGTERM` or `SIGINT`, or a standalone or game instance runs `stop`, and everything is saved | status 0 |
| cannot save something during a stop, [has a hung or crashed tick](#a-hung-or-crashed-tick), or cannot start | status 1 |
| is killed, such as by the kernel when memory runs out | a signal, no status |

What a restart costs depends on the mode:

| `mode` | While it restarts |
|---|---|
| `standalone` | Players are disconnected and join again |
| `game` | The proxy [moves its players](clusters.md#restart-a-game-instance). A killed or hung instance loses what it had not saved, and its players go to [the fallback](clusters.md#when-a-game-instance-is-lost) |
| `proxy` | Its players [are sent to another proxy or disconnected](clusters.md#when-a-proxy-stops). A killed proxy disconnects them. Run two |
| `service` | Play goes on. Nobody can join or change instance ([what waits](clusters.md#back-up-the-service-instance)) |

Restart every mode on failure, and start the instances in any order: each one waits for the others. A proxy and a service instance have no tick, so `max-tick-time-ms` does not apply to them.

A stop takes time: a game instance waits up to 10 seconds for its players to move, then up to 10 seconds for connections to close, then saves. A service manager that kills the process before the save is done loses data, so give it 2 minutes. A unit of `Type=notify` is [asked for more](#systemd) by a longer save.

### systemd

```ini
[Unit]
Description=Orewyn
Wants=network-online.target
After=network-online.target
# Give up after 5 starts in 10 minutes, such as on a config that is wrong.
StartLimitIntervalSec=600
StartLimitBurst=5

[Service]
Type=notify
User=orewyn
# The folder of orewyn.toml. Each instance needs its own.
WorkingDirectory=/srv/orewyn
ExecStart=/usr/local/bin/orewyn
Restart=on-failure
RestartSec=10
# Loading large worlds for the first time takes a while.
TimeoutStartSec=600
TimeoutStopSec=120
WatchdogSec=30

[Install]
WantedBy=multi-user.target
```

- `Restart=on-failure` starts the instance again after status 1 or a kill, and leaves it stopped after `stop`. With `Restart=always`, `stop` restarts it, and only `systemctl stop` keeps it down.
- After 5 starts in 10 minutes the unit stays failed. Read `journalctl -u orewyn`, repair the cause, then run `systemctl reset-failed orewyn` and `systemctl start orewyn`.
- The unit has no [console](#console). Use [RCON](#rcon) for commands.

With `Type=notify` the instance tells systemd how it is ([ADR-3750](../adr/ADR-3750-systemd-reads-the-state-of-the-health-checks.md)). It says what the [health checks](#health-checks) answer, with `health.enabled` off too:

| Message | Sent when | Effect |
|---|---|---|
| `READY=1` | the instance first takes players | `systemctl start` returns, and the units ordered after this one start |
| `STATUS=` | `/ready` changes its answer | `systemctl status` shows `ready`, or the reason |
| `WATCHDOG=1` | `/live` answers 200, with `WatchdogSec` set | a tick that hangs for `health.hung-after-ms` ends the messages, and systemd restarts the instance `WatchdogSec` later |
| `STOPPING=1` | a stop begins, also from `stop` in the game | |
| `EXTEND_TIMEOUT_USEC=` | during a stop, and while a started instance is not ready | a long save is not killed, for 30 minutes at most. A proxy that waits for a game instance is not restarted |

Without `NOTIFY_SOCKET`, as outside systemd, nothing is sent. `max-tick-time-ms` still ends a process whose tick hangs.

### Docker

```yaml
services:
  game-1:
    image: my-orewyn # Orewyn publishes no image
    working_dir: /srv/orewyn
    volumes: ["./game-1:/srv/orewyn"]
    restart: unless-stopped
    stop_grace_period: 2m
```

- The image needs the CA certificates of its system, such as the package `ca-certificates`. Without them the instance does not start.
- `restart: unless-stopped` also starts the instance after a reboot. It starts it again after `stop` too, so stop it with `docker compose stop`.
- `restart: on-failure` leaves it stopped after `stop`, but Docker does not start it again after its daemon restarts.
- Docker kills a container 10 seconds after `docker stop` unless you set `stop_grace_period`, or `--stop-timeout` with `docker run`.
- Start `orewyn` as the entry point in exec form (`ENTRYPOINT ["orewyn"]`). A shell in between does not pass `SIGTERM` on.

In Kubernetes, a Deployment or StatefulSet always restarts its pods, also after `stop`. Set `terminationGracePeriodSeconds: 120`, because the default is 30.

## What is redacted

The log and crash reports show `<redacted>` for the RCON password, the management secret and for plugin settings whose names look like secrets, and `<ip>` for every IP address except loopback and unspecified ones. This holds for standard output and the log files alike. `log.player-addresses = true` keeps the addresses in both, not in crash reports; secrets stay hidden. Log files with addresses are personal data: limit who reads them and keep `log.max-files` no higher than you need. The replay of a crash report also shows `<redacted>` for the path below a plugin's prefix, the query, the body and most header values of each HTTP request. The recording in `replay.path` is not redacted: treat it as private.
