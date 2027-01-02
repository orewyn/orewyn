# Clusters

This guide is for admins. The proxy mode is not finished ([proxy milestone](../milestones/proxy.md)): players join through a proxy, [plugins can route them](#plugins) and an operator or a plugin can [move them](#move-players) between game instances, the instances share player data when they have a [service instance](#the-service-instance), and the players of a game instance that is [lost](#when-a-game-instance-is-lost) or [restarts](#restart-a-game-instance) move to another one.

## Make the certificates

Each instance of a cluster has a name (1 to 63 of `a-z`, `0-9` and `-`), a role (proxy, game or service) and a certificate. One command makes the cluster CA, if the folder has none, and the certificates:

```sh
orewyn certs cluster-certs --proxy proxy-1 --game game-1 --game game-2 --service store-1
```

| File | What it is | Where it goes |
|---|---|---|
| `ca.pem` | The CA certificate | Every instance |
| `ca.key` | The CA key, which makes new certificates | Nowhere: keep it off the instances |
| `<name>.pem` | An instance's certificate | That instance |
| `<name>.key` | Its private key | That instance only |
| `crl.pem` | The revoked certificates, once [there is one](#revoke-a-certificate) | Every instance |

Run the command again with the same folder to add an instance. It never overwrites a file. Certificates are valid for 365 days, or `--days <n>`; the CA for 10 years. No certificate lasts longer than the CA. Once `ca.pem` has expired, no link opens: delete the whole folder, make a new CA and replace every certificate. Keys are created readable by their owner only (on Windows, restrict the folder yourself). A start warns when other users can read the key of the instance or a `ca.key` beside it.

To replace a certificate before it expires, [revoke it](#revoke-a-certificate): the same steps make the new one. Do not only delete the two files. The command revokes the certificate that is in the folder, so it cannot revoke one whose file is gone, and that one stays valid until it expires.

## Revoke a certificate

If the key of one instance leaks, revoke its certificate. The other instances keep theirs. If you replaced that certificate earlier and deleted its file, make a new CA instead.

1. On the machine that has `ca.key`, revoke the certificate and make a new one:

   ```sh
   orewyn certs cluster-certs --revoke game-1 --game game-1
   ```

2. Copy `crl.pem` to the certificates folder of **every** instance. Copy to a temporary name first, then rename, so that no instance reads half a file.
3. Copy the new `game-1.pem` and `game-1.key` to that instance and restart it. To replace a key that did not leak, do this before step 2, so that its links do not end early.

A running instance reads `crl.pem` every 5 seconds, ends open links to a revoked instance and opens no new one. It needs no restart. An instance that did not get the list still accepts the old certificate.

Keep `crl.pem` on each instance: an instance that starts without it forgets the revocations. A `crl.pem` that cannot be read, or that another CA signed, stops the start. The command keeps the old files as `game-1.revoked-<serial>.pem` and `.key`. If `ca.key` leaks, delete the whole folder, make a new CA and replace every certificate.

## Start the instances

`mode` in `orewyn.toml` says what an instance is: `standalone` (the default), `proxy`, `game` or [`service`](#the-service-instance). Each instance of a cluster needs its name and its certificate folder.

A game instance runs worlds and plugins, takes no player connection, and accepts links from proxies on `cluster.listen`. The default listens on this machine only; for a proxy on another machine, give an address on the private network. One address may have 4 connections in the handshake at once; a link over that is closed, and the dialer tries again.

```toml
mode = "game"

[cluster]
name = "game-1"
certificates = "cluster-certs"
listen = "10.0.0.11:25566"
```

The normal binary runs every mode. To build one without the Java protocol code, for game instances only, run `cargo build --release -p orewyn --no-default-features --features instance` ([ADR-0385](../adr/ADR-0385-game-build.md)). It refuses `standalone` and `proxy`, and runs `game` and `service`.

A proxy runs no world, and only the [plugins of the role `proxy`](#plugins). Players connect to it on `bind` and `port`. It dials every game instance in `cluster.games`, and dials one again when its link ends.

```toml
mode = "proxy"

[cluster]
name = "proxy-1"
certificates = "cluster-certs"

[cluster.games]
game-1 = "10.0.0.11:25566"
game-2 = "10.0.0.12:25566"
```

The names must be the names in the certificates, and the role of each certificate must match the mode. A listener that a mode does not open cannot be switched on: `query` on a game instance, and `rcon`, `management`, `http` and `query` on a proxy or a service instance. [Metrics](telemetry.md) work in every mode.

## External instances

A proxy can also send players to a Paper or vanilla server of the same Java version. Name each one in the proxy's config, and let a [proxy plugin](#plugins) pick it by name:

```toml
[cluster.external.lobby]
address = "10.0.0.20:25565"
```

In the server's `server.properties`, set `online-mode=false`: the proxy has checked the player already. The server then trusts whoever reaches it, so **let only the proxy connect to it**, with a firewall or a private network. A vanilla or Paper server that has its whitelist on refuses everyone who is not on it.

### Forwarding the player to Paper

Without forwarding, the server sees the proxy's address and gives each player an offline UUID and no skin. Paper can take the real identity from the proxy with Velocity's "modern" forwarding ([ADR-0297](../adr/ADR-0297-forwarding-to-external-instances.md)):

```toml
# orewyn.toml of the proxy
[forwarding]
secret-file = "forwarding.secret"   # or set OREWYN_FORWARDING_SECRET

[cluster.external.lobby]
address = "10.0.0.20:25565"
forwarding = "velocity"
```

```yaml
# config/paper-global.yml of the Paper server
proxies:
  velocity:
    enabled: true
    online-mode: true   # the proxy's `online-mode`
    secret: the same text as in forwarding.secret
```

The secret needs at least 12 bytes, as the one Velocity generates has: the proxy does not start with a shorter one.

Keep `online-mode=false` in `server.properties`. A player is refused if the secrets differ, or if the instance does not ask for forwarding.

A vanilla server has no forwarding: leave `forwarding` at its default, `"none"`. It sees the proxy's address, and `ops.json`, bans and player data there go by the offline UUID.

Every server that has the secret can log in as any player on the others, so give it only to servers you trust as much as the proxy. The forwarded data has no nonce or timestamp, so whoever can read the link to the server can send it again. Keeping the server reachable by the proxy only matters with forwarding too.

There the proxy only carries the packets: the player list, `ban` in play and the plugins of game instances do not reach them.

A player moves to and from an external instance on the same connection, as between game instances ([ADR-0298](../adr/ADR-0298-switching-to-external-instances.md)). `/instance <name>` or a plugin's [move](#move-players) names an external instance as it names a game instance, and `/instance` works on an external instance too. For a player who [may not run it](#allow-or-deny-a-proxy-command-to-a-player), the line goes to the external instance. A plugin of the external server moves a player as it would behind BungeeCord or Velocity, operator or not: it sends `Connect` and the instance's name on the `BungeeCord` channel ([ADR-0484](../adr/ADR-0484-moves-on-the-bungeecord-channel.md)). No setting is needed on the server, and `bungeecord: false` can stay. No other message of that channel, such as `GetServers` or `ConnectOther`, is answered.

```java
ByteArrayDataOutput out = ByteStreams.newDataOutput();
out.writeUTF("Connect");
out.writeUTF("game-1");
getServer().getMessenger().registerOutgoingPluginChannel(this, "BungeeCord");
player.sendPluginMessage(this, "BungeeCord", out.toByteArray());
```

The external instance logs the player in again at each move, so its own data for the player is what it saved last. What that instance refuses, such as a ban or a full server, is told to the player, who stays where they are.

## The service instance

A service instance keeps the data that the cluster shares. It keeps the [players](#players-across-instances) of the game instances that name it and shares their [operators and bans](#operators-and-bans), their [chat](#chat) and their [private messages](#private-messages). It runs no world, only the [plugins of the role `service`](#shared-plugin-state), needs no vanilla data, and accepts links from game instances on `cluster.listen`.

```toml
mode = "service"

[cluster]
name = "store-1"
certificates = "cluster-certs"
listen = "10.0.0.10:25566"

[service]
path = "service.db"
```

Each game instance names it, with the name of its certificate:

```toml
[cluster.service]
store-1 = "10.0.0.10:25566"
```

`service.path` is one SQLite file, created when missing for the instance user only, with `-wal` and `-shm` files beside it. A file that exists keeps its mode, and a start warns when other users can read it (`cluster.outbox` too). A write is on disk when it returns, so a kill or a power cut leaves the file usable. Keep it on a local disk, in a folder that only the instance user reads, and do not copy it with other tools while the instance runs. On one machine, give the service and a game instance different `listen` ports.

### Back up the service instance

The service instance copies its storage on the schedule of its own config. It has no console, so there is no `backup` command for it:

```toml
[backup]
folder   = "backups"
interval = 72000     # an hour, at 50 ms a tick; 0, the default, makes none
keep     = 10        # the oldest are removed
```

It keeps answering while it copies, and each backup is one consistent state of the storage. On Unix only the instance user can read the database in a backup, and the one that a restore puts back. A backup that an earlier version made keeps its mode: run `chmod -R go-rwx backups` once. To restore, stop the service and the game instances, and run on the machine of the service:

```sh
orewyn restore <name> --config orewyn.toml
```

The name is that of a folder in `backup.folder`, such as `2026-12-25_03-00-00`. The database that was there is renamed to `<path>.before-restore-<name>`, with its `-wal` and `-shm` files. Nothing can tell whether the service still runs: stop it first, or what it writes goes into the renamed file. A game instance keeps the writes that have not arrived in its outbox, and they are applied to the restored storage when it links again.

While the service is down, game instances start and play goes on. They dial again, at most 10 seconds apart.

What a game instance writes to the service waits in its outbox, the file `cluster.outbox` (default `outbox.db`), and arrives once and in order when the service is back, also after a restart of the game instance ([ADR-0300](../adr/ADR-0300-outbox.md)). Operators and bans go this way, and a program that embeds the instance writes its own values with `Instance::outbox`. It is created for the instance user only. Give each instance its own file on a local disk, keep it as you keep a world, and do not delete it while writes may wait. When the writes that wait reach 256 MiB, further writes are refused.

A program that embeds the instance can also take a value for this instance alone: `Outbox::claim` answers with it and with the epoch to write with, or says which instance holds it, and `Outbox::release` gives it up after the last write. A write or release with another epoch than the stored one is refused. A key that was never claimed has the epoch 0. A key under `access/` cannot be claimed. An instance that is not linked keeps what it holds for 25 seconds ([ADR-0457](../adr/ADR-0457-the-service-hands-a-key-to-one-instance.md)). A claim fails while the service is away.

If the service cannot make a write, such as on a full disk, its log says why, and the writes of that game instance wait until it can.

### Shared plugin state

A plugin that lists the role `service` runs once for the cluster, here, and the plugins of the game instances call it ([cluster scope](sdk/contracts.md#cluster-scope)). Put its package into the plugin folder of the service instance and approve its permissions there, and `plugins.approved` of the caller on each game instance must list the contract that it calls, such as `"acme:bank/api"`. A provider that uses the database needs `[database]` in the config of the service instance. While the service is down, calls fail and play goes on; what the provider keeps in memory is lost when the service process ends.

## Chat

What a player says reaches the players of every game instance that names the same service instance ([ADR-0473](../adr/ADR-0473-chat-goes-through-the-service-instance.md)). There is nothing to set up.

- The line arrives as the instance of the sender shows it, after its chat plugins.
- A line from another instance is not signed. Players cannot report it, and blocking its author does not hide it. Signed chat works among the players of one instance ([`chat-signing`](configure.md#signed-chat) of the proxy).
- A line whose readers a plugin picked, such as team chat or a muted player, stays on that instance. A plugin that takes one reader out of every line therefore keeps all chat there.
- A line also stays when the call of a plugin that can pick readers fails or misses its deadline ([ADR-3197](../adr/ADR-3197-a-line-stays-when-its-readers-are-unknown.md)). On its own instance it then goes to every player that no other plugin removed.
- A click that tells a plugin does not work on the other instances; other clicks and hovers do.
- While the service instance is away, chat goes on within each instance. What was said then is not sent later.
- `say` and `me` reach the players of one instance.

### Private messages

`/msg`, `/tell` and `/w` with a player's name reach that player on any game instance of the same service instance ([ADR-0483](../adr/ADR-0483-private-messages-across-instances.md)). The sender of one to another instance reads the confirmation a moment later.

- While the service instance is away, a player of another instance is not found.
- A selector such as `@a`, the console and RCON reach the players of their own instance only.
- Tab completion offers the players of the own instance only.

## Operators and bans

## What players see

A new player goes to the first linked game instance of `cluster.games` by name, unless a [proxy plugin](#plugins) picks a game instance or an [external one](#external-instances). While none is linked, the proxy closes new connections. A lost link [moves its players](#when-a-game-instance-is-lost) to another instance.

| Set on the proxy | Set on the game instance |
|---|---|
| `bind`, `port`, `online-mode`, `forwarding`, `motd`, `favicon`, `join`, `compression`, the connection and packet limits, the player count that the server list shows, `enable-status`, `hide-online-players`, `player-idle-timeout` | Worlds, spawn points, view and simulation distance, plugins, game rules, the player limit that a login is checked against, `enforce-whitelist`, `op-permission-level` |

The proxy needs the vanilla data in `data-dir`, of the same release as the game instance. It needs no [data packs](worlds.md) and no plugin files for them: each game instance sends it the tags of its own, and the [registry entries](worlds.md#added-entries) that its packs and plugins add. A player gets those of the game instance that they are on, so two game instances can add different entries. A proxy from before link version 21 cannot take entries: a game instance that adds some ends the link and logs why. Upgrade that proxy. A game instance that adds none links with it as before. Both check their own `banned-players.json`, `banned-ips.json` and whitelist, so `ban` and `whitelist` on the game instance hold; the game instances [share their bans](#operators-and-bans), a proxy does not take part. `ops.json` of the game instance decides what commands a player may run. `ops.json` of the proxy decides who its chat spam check lets through: list an operator in both. Players of two proxies on one game instance see each other in the world and in the tab list. The tab list of a proxy's player also holds those of every other game instance of that proxy, with the name and order that [plugins](#plugins) of their instance set for everyone, and without those that a plugin there unlisted for everyone. `/list` and chat cover one game instance. The server list of a proxy names and counts its own players only.

## Plugins

The `roles` of a plugin's manifest decide where it loads: `proxy` on a proxy, `game` (the default) on a game or standalone instance, `service` on the service instance, or more than one. Each instance reads its own `[plugins]` table and plugin folder, so a plugin goes into the folder of every instance that should run it, and needs its permissions approved there. The log says why a plugin is off.

A proxy raises two events of the server: `orewyn:player/login`, before the game instance raises its own, and [`orewyn:player/switch`](#move-with-no-loading-screen). At the login a proxy plugin can refuse the login, or set `instance` to the name in `cluster.games` or `cluster.external` where the player goes:

```rust
#[orewyn::on("orewyn:player/login")]
fn login(&mut self, _: &mut Ctx, ev: &PlayerLogin) -> Decisions<PlayerLogin> {
    match ev.name.as_str() {
        "Alex" => Decisions::new().set_instance("game-2"),
        _ => Decisions::new(),
    }
}
```

```toml
[[plugin]]
id = "acme:router"
version = "0.1.0"
roles = ["proxy"]

[plugin.events."orewyn:player/login"]
decide = { instance = ["set"] }
```

A name that is neither a linked game instance nor an external one refuses the login. A player who [moves](#move-players) later is not checked by the proxy again. On a proxy, `online` of the login is the number of its connections and `max` is no limit.

## A load balancer

Behind a TCP load balancer, such as one in front of two proxies, every player has the balancer's address: the limits for each address count them as one, and `ban-ip` bans everyone. Turn the PROXY protocol on in the balancer (HAProxy: `send-proxy-v2` on the server line), and name the balancer on each proxy, or on a standalone instance:

```toml
proxy-protocol-trusted = ["10.0.0.5", "10.1.0.0/16"]
```

Each connection to the game port must then come from a listed address and start with a header of version 1 or 2. The player's address is the one in the header, for limits, bans and the login event. Every other connection is closed, so a player can no longer connect to the instance directly. List only addresses that nobody else can send from: whoever is listed chooses the address that a player has. The instance logs a refused connection at `debug`.

## Move players

The proxy provides `/instance`. An operator whom the **proxy's** `ops.json` lists with level 2 or higher, or whom a [permission plugin allows](#allow-or-deny-a-proxy-command-to-a-player), moves players to another instance, by its name in `cluster.games` or `cluster.external`:

```text
/instance game-2
/instance game-2 Alex
```

The client completes the names. The second form takes a player's name or UUID, `@s` or `@p` for the sender, or `@a` for everyone on the sender's instance. The game instance never gets the line, and its `ops.json` does not count. `commands.disabled = ["instance"]` on the proxy turns the command off ([ADR-3424](../adr/ADR-3424-the-proxy-provides-the-instance-command.md)). A plugin on a game instance moves a player with `ctx.send_to_instance(player, "game-2")` and the permission `host:clients/manage` ([cookies and transfers](sdk/events.md#cookies-and-transfers)). The connection stays: the client shows its loading screen and enters the new world, unless a proxy plugin [skips the screen](#move-with-no-loading-screen). The new instance checks the player as at a login, so its bans, whitelist, player limit and plugins hold; a player that it refuses is told why and stays. The new instance gets the cookies that its plugins list, and without a [service instance](#players-across-instances) each instance keeps its own player data, so a player has another inventory on each.

### Allow or deny a proxy command to a player

A permission plugin on a game instance decides who of its players runs `/instance` (`orewyn:command.instance`) and `/proxy-version` (`orewyn:command.proxy-version`), as for [any other command](commands.md#permissions-of-single-players) ([ADR-3548](../adr/ADR-3548-a-game-instance-tells-the-proxy-who-may-run-its-commands.md)):

- An allowed player sees and runs the command without a level in the proxy's `ops.json`. An allowed `/instance` also moves other players.
- A denied player neither sees nor runs it, operators included.
- Where the plugin says nothing, the level of the proxy decides.
- The plugin goes in the `plugins.dir` of each game instance, not of the proxy. After a move, the new instance decides.
- On an [external instance](#external-instances), what the last game instance said still holds. A player who goes to an external instance at login has the level of the proxy.
- `commands.disabled` of the proxy turns a command off for everyone.

### See what the proxy runs

`/proxy-version` shows the Minecraft version, the Orewyn version and the commit of the proxy, in the lines of `/version`. Every player may run it, on a game instance and on an external instance. `/version` still answers for the instance that the player is on. To restrict the command, set `"orewyn:command.proxy-version" = 2` in `commands.permissions` of the proxy; to turn it off, add `proxy-version` to its `commands.disabled`. A standalone instance and a game instance do not have the command ([ADR-3426](../adr/ADR-3426-the-proxy-provides-the-proxy-version-command.md)).

### Move with no loading screen

A plugin of the proxy can keep the client in play on a move between two game instances. The player sees the new instance take the place of the old one, which works best when both hold the same world and put the player at the same spot:

```rust
#[orewyn::on("orewyn:player/switch")]
fn switch(&mut self, _: &mut Ctx, ev: &PlayerSwitch) -> Decisions<PlayerSwitch> {
    match ev.to.as_str() {
        "game-2" => Decisions::new().skip_loading_screen(),
        _ => Decisions::new(),
    }
}
```

```toml
[plugin.events."orewyn:player/switch"]
decide = { loading-screen = ["cancel"] }
```

A plugin on a game instance [changes a player's world](worlds.md#move-with-no-loading-screen) with no loading screen without a proxy.

`ev.from` and `ev.to` name the instances. Each instance still saves its own player data: with a [service instance](#players-across-instances) the player keeps position and inventory.

The screen shows in spite of `skip_loading_screen` in two cases:

- The registry data differ, so the client lacks entries. `ev.same_registries` is then `false`.
- The player lands in a world of another dimension type, such as the Nether, with its own sky and height.

`skip_loading_screen_unchecked` skips the screen in those cases too, and needs `checks = ["cancel"]` in `decide`. The client keeps what it has: an entry that it does not know, or chunks of another height, can end its connection. A move to or from an [external instance](#external-instances) always shows the screen.

## When a game instance is lost

A proxy counts a game instance as lost when their link ends: at once when its process dies or closes the link, and after 30 seconds without a byte when it hangs or the network fails. Its players stay connected. They read that the instance is gone, and the proxy asks other instances to take them until one does:

```toml
# orewyn.toml of the proxy
[cluster]
fallback = ["game-2", "holding"]
```

The names are of `cluster.games` or `cluster.external`, tried in this order and then again from the start. Without `fallback`, every linked game instance is tried by name. A player whom no instance takes within 60 seconds is disconnected with a reason. An instance that refuses them, such as by its whitelist or player limit, is passed over, and the lost instance takes them back if the list names it and it links again in time.

The new instance checks the player as at [a move](#move-players), and the plugins of the proxy are not asked. With a [service instance](#players-across-instances) the player arrives with what was last saved, once the service has not heard from the lost instance for 25 seconds. Without one, they have what the new instance knows of them.

A **holding world** is an ordinary game instance that does nothing else: a small world, last in `fallback`, with no `[cluster.service]`, so it takes players at once. Players then wait there until they or a plugin move on.

Players on an external instance that is lost are disconnected.

## Upgrade a cluster

Upgrade one instance at a time and the players stay connected ([ADR-0303](../adr/ADR-0303-a-rolling-upgrade-goes-service-games-proxies.md)). The cluster runs on while some instances are upgraded, because each release links with the release before it ([ADR-0498](../adr/ADR-0498-the-link-speaks-back-to-the-last-release.md)). An upgrade that skips a release may be refused, with an error that names the link versions of both instances: upgrade through each release, or stop the whole cluster. A cluster built from main before [#1386](https://github.com/orewyn/orewyn/issues/1386) is stopped as a whole once, to take the new handshake. Proxies need [`transfer-to`](#when-a-proxy-stops), and you need two game instances and two proxies, or the players of the only one wait or are disconnected. [A proxy that stops](#when-a-proxy-stops) still disconnects a player on an external instance, and one who is logging in or changing instance.

1. **The service instance.** Stop it and start the new version. Players play on, and their saves wait at the game instances. Nobody can join or change instance until it is back. Wait until every game instance logs `service instance linked`.
2. **The game instances**, one at a time, as in [Restart a game instance](#restart-a-game-instance).
3. **The proxies**, one at a time, as in [When a proxy stops](#when-a-proxy-stops).

Keep to this order. Never restart a game instance while the service instance is down: its players cannot be moved, and what they did since the outage began stays in its outbox until it runs again.

A release with another Minecraft protocol version cannot be rolled out this way: a proxy takes no game instance of another protocol version. Stop the whole cluster and start it again.

## Restart a game instance

Stop a game instance as usual, with `stop` or `SIGTERM`. It first asks its proxies to move its players, so a rolling upgrade drops nobody:

1. The proxy sends it no new players and moves the players it has, along the same order as for [a lost instance](#when-a-game-instance-is-lost). They read that the instance is restarting.
2. The instance saves and lets go of each player, and stops once all are gone, or after 10 seconds.
3. Start the new version. The proxy links to it by itself.

Restart one game instance at a time, and wait until the proxy logs that it is linked. With only one game instance the players wait at the proxy, and are disconnected if it is not back within 60 seconds. A proxy of the release before moves the players only when the link ends.

## Restart policies

Set systemd or your container runtime to restart each instance that fails, and give a stop 2 minutes. [Restart policy](operations.md#restart-policy) has a unit file, a Compose file and what a restart costs in each mode. The instances can start in any order.

With systemd, one template unit, `orewyn@.service`, runs every instance of a machine, each from its own folder:

```ini
[Unit]
Description=Orewyn %i
Wants=network-online.target
After=network-online.target

[Service]
Type=notify
User=orewyn
# /srv/orewyn/game-1/orewyn.toml for orewyn@game-1.
WorkingDirectory=/srv/orewyn/%i
ExecStart=/usr/local/bin/orewyn
Restart=on-failure
RestartSec=10
TimeoutStartSec=600
TimeoutStopSec=120
WatchdogSec=30

[Install]
WantedBy=multi-user.target
```

A proxy tells systemd that it is ready only once a game instance can take a player. To start it after one, add `After=orewyn@game-1.service` with `systemctl edit orewyn@proxy`. Never order a game instance after its proxy: the proxy would wait for a game instance that waits for the proxy. [What the instance tells systemd](operations.md#systemd) has the messages.

To let an orchestrator see which instance is alive and takes players, turn on [health checks](operations.md#health-checks) on each one. A proxy is ready while a game instance can take a player, and a service instance while its storage answers.

## When a proxy stops

A proxy that stops, such as for an upgrade, disconnects its players unless it knows where to send them ([ADR-0492](../adr/ADR-0492-a-stopping-proxy-transfers-its-players.md)):

```toml
# orewyn.toml of each proxy
allow-transfers = true

[cluster]
transfer-to = "play.example.org:25565"
```

`transfer-to` is an address as the players' clients reach it: the [load balancer](#a-load-balancer) in front of the proxies, or one other proxy. The proxy stops taking connections and sends each player in play a transfer there. Their client connects again and logs in, without a click. The proxy that they reach needs `allow-transfers = true`, or it refuses them.

To restart or upgrade proxies, do it one at a time, and wait until the one before takes players again. The new proxy treats the players as new ones: they go to the first linked game instance by name, or where its plugins send them, which may not be the instance that they were on. With a [service instance](#players-across-instances) they keep their inventory and position wherever they arrive.

A player on an [external instance](#external-instances), and one who is still logging in or changing instance, is disconnected. So is every player of a proxy that is killed.

## Players across instances

A game instance that names a service instance in `[cluster.service]` keeps its players there instead of in its world folder. A player then has the same inventory, position, health, experience, recipes, effects, advancements, statistics and plugin values on every such instance ([ADR-0458](../adr/ADR-0458-a-game-instance-holds-its-players.md), [ADR-0459](../adr/ADR-0459-advancements-and-statistics-in-the-player-file.md)). The position is restored as it was saved, in the world of the same ID if the instance has one and at the spawn point if not.

A player is saved when they leave, every five minutes and when the instance stops. An instance that is killed loses what happened since the last save, and nothing else. Its players can join another instance once the service has not heard from it for 25 seconds; they wait that long in the loading screen.

While the service is away, players who are online go on playing, and their saves wait in the outbox and arrive later. A join or a switch is refused with a reason, so nobody starts with an empty inventory.

A player whom the service does not know yet brings the player file, advancements and statistics of the default world of the instance that they join first. So an instance that joins a cluster keeps its players, but a player who played on several instances before keeps only what the first one they join had.

## Two proxies

Run two or more proxies with the same `cluster.games` [behind a load balancer](#a-load-balancer), each with a certificate of its own. When one dies, its players lose the connection and can join through another at once. One that [stops](#when-a-proxy-stops) can send them there itself.

A player has one connection to the cluster: a second login ends the first with "You logged in from another location", as on a vanilla server ([ADR-0302](../adr/ADR-0302-the-newest-login-wins-across-proxies.md)). Proxies that send a player to different game instances need the [service instance](#the-service-instance) for this. Without it, each game instance knows its own players only.

## Traces

To follow a login through a cluster, [switch traces on](telemetry.md#traces) on each instance:

1. Set `otlp.endpoint` and `otlp.traces = true` on each instance.
2. Give each instance the same `otlp.traces-sample-ratio`. Each one applies its own ratio to the trace, so different values give traces with parts missing.
3. Search your collector for `player.login`.

A move to another game instance does not start a trace.

## The link

Instances talk over TCP with mutual TLS 1.3. A game instance believes whoever its proxy signs for, so give a proxy certificate only to a proxy that you run. A proxy drops a player whose connection falls 32 MiB behind. Keep the link port on a private network. Instances of one release and of the release before can talk to each other, so [upgrade one instance at a time](#upgrade-a-cluster).

## Player identity

The proxy signs who each player is, and a game instance accepts each signed identity once ([ADR-0292](../adr/ADR-0292-signed-player-identity.md)). Keep the clocks of the proxy and game hosts in step (NTP): an identity is refused when it is over 30 seconds old or over 5 seconds ahead. A game instance also accepts none for about 5 seconds after its start, so logins in that moment fail and the player has to try again.

A game instance logs `a player's identity is refused:` with the proxy's name and the reason, such as `token too old` or `token from the future: check the clocks`. It warns once for each link; later refusals on that link are at `debug`.
