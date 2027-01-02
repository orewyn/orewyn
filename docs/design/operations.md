# Failure handling, security, versioning and the proxy

## Failure handling

| Failure | Detection | Effect | Recovery |
|---|---|---|---|
| Plugin trap | Wasmtime trap | That plugin copy only | New copy, restore from the last save. Pause after repeated traps, unless a world uses the plugin ([plugins](plugins.md)). |
| A chunk step of a generator fails | The step returns an error or traps | That chunk, and those that need it | Tried again at once, then after 1 second, doubling to 1 minute. The third failure in a row raises `orewyn::alert`. |
| A plugin that a world or a required check needs does not load | The start | The instance | The start stops with an error that names the plugin. |
| A required check (`closed = true`) traps, hangs or gives no valid answer | The call | What it was asked about is cancelled, but not a command with no free text; the player is told | New copy at once; the plugin is never paused. `orewyn::alert` once. |
| Native plugin panic or hung tick | Panic, or the watchdog | The game instance | The process exits with status 1 and the service manager restarts it. Players reconnect, or the proxy moves them. |
| Game instance crash or hang | The link ends, at once or after 30 seconds of silence | Players on that instance | The proxy moves players to another instance, in the order of `cluster.fallback`, on the same connection ([ADR-0301](../adr/ADR-0301-players-of-a-lost-instance-move.md)). |
| Game instance stops cleanly | It says so on the link | Players on that instance | The proxy moves them first, in the same order, and sends it no new players; then the instance stops ([ADR-0489](../adr/ADR-0489-a-stopping-instance-drains.md)). |
| Proxy crash | Lost connections | Clients on that proxy | Clients reconnect to another proxy. Run 2 or more proxies behind a load balancer. The newest login of a player wins across them ([ADR-0302](../adr/ADR-0302-the-newest-login-wins-across-proxies.md)). |
| Proxy stop | The process is told to stop | Clients on that proxy | With `cluster.transfer-to`, the proxy sends the players in play to another proxy ([ADR-0492](../adr/ADR-0492-a-stopping-proxy-transfers-its-players.md)). Without it they are disconnected. |
| Cluster service outage | Call errors | Cluster-scope calls | Calls return errors. The game continues. Writes go to an outbox and retry. |

- The host saves the worlds, with the entities, components and plugin data in them, at one tick boundary. A save is complete or it is not used. The memory of plugins and their timers are not saved, so a restart loses them, and a backup does not hold them ([ADR-0475](../adr/ADR-0475-backups-hold-only-what-a-restart-keeps.md)).
- Writes to the service instance go through the outbox of a game instance, a file, so they also survive its restart. Outbox writes have sequence IDs. A repeated write has no effect, and writes arrive in order ([ADR-0300](../adr/ADR-0300-outbox.md)).
- A game instance claims data that has one writer and releases it after its last write. A new holder gets a higher epoch, so late writes of an earlier one are refused ([ADR-0457](../adr/ADR-0457-the-service-hands-a-key-to-one-instance.md)).
- A game instance with a service claims each player before they join, saves them to the service and releases them after they leave, so they keep their inventory, position, advancements and statistics on every instance. A join that cannot claim is refused ([ADR-0458](../adr/ADR-0458-a-game-instance-holds-its-players.md), [ADR-0459](../adr/ADR-0459-advancements-and-statistics-in-the-player-file.md)).

## Security

The threat model, the rules and the check behind each rule are in [security.md](security.md). The points below are the cluster's part of it.

- Game instances accept links only from proxy instances of the same cluster, and a service instance only from game instances of it. Links use mTLS with cluster certificates, which carry the instance's name and role ([ADR-0120](../adr/ADR-0120-cluster-certificates.md)).
- The proxy signs each player identity with the key of its certificate. The token includes a nonce, a timestamp and the receiving instance. Game instances refuse a repeated or old token ([ADR-0119](../adr/ADR-0119-signed-identity-tokens.md), [ADR-0292](../adr/ADR-0292-signed-player-identity.md)).
- Every length on the link has a limit, its queues are bounded and its waits time out ([ADR-0146](../adr/ADR-0146-link-framing-versions-and-backpressure.md)). The link port belongs on a private network.
- A leaked key is revoked with the CA key, and the new list goes to every instance ([ADR-3275](../adr/ADR-3275-a-cluster-revocation-list.md)). A leaked CA key needs a new CA.
- A proxy logs in to an external instance itself and then carries the packets ([ADR-0296](../adr/ADR-0296-external-instances.md)). The instance runs with `online-mode=false`, so only the proxy may reach it. Paper can take who the player is by forwarding ([ADR-0297](../adr/ADR-0297-forwarding-to-external-instances.md)).
- Velocity-compatible forwarding uses a shared secret, in both directions: to external instances, and to a standalone instance that accepts players from a proxy. Its payload is signed but has no nonce or timestamp, so it is weaker than Orewyn's own identity: only the proxy may reach such an instance.
- An instance that accepts forwarding refuses every login without a valid answer, and never logs the secret ([ADR-0122](../adr/ADR-0122-accepting-forwarding-in-a-standalone-instance.md)). The secret has at least 12 bytes ([ADR-0482](../adr/ADR-0482-a-forwarding-secret-has-at-least-12-bytes.md)).
- Plugins run in a sandbox. They get only the host imports that their manifest permissions grant.
- A third-party native plugin runs only if the admin approves it. It is not in the sandbox.

## Operator tools

- On a terminal the console is a line editor with history and completion from the command registry; the log prints above its prompt ([ADR-0247](../adr/ADR-0247-the-console-is-a-line-editor.md)).
- Metrics, RCON and crash reports are described in the [operations guide](../guides/operations.md). Metrics and RCON are off by default and bind to localhost.
- The [Query protocol](../guides/operations.md#query) is off by default, binds to localhost, and answers from the edge, never from a tick ([ADR-0254](../adr/ADR-0254-the-query-listener.md)).
- The vanilla management protocol is served on its own listener, off by default, on localhost, with TLS. One table of methods makes both the dispatch and `rpc.discover`, and each call reaches the kernel as a recorded input ([ADR-0253](../adr/ADR-0253-the-management-protocol.md)). Its notifications of the access lists come from the store that all commands use ([ADR-0315](../adr/ADR-0315-players-and-access-lists-over-management.md)). It saves, stops and messages the instance, and is served from before the worlds load until after the last save ([ADR-0316](../adr/ADR-0316-save-stop-message-and-follow-over-management.md)). It reads and changes the game rules of the default world's save and ten settings. A changed setting lasts until the instance stops and is never written to the config file; a game instance does not serve the settings of the server list, transfers or view distance ([ADR-0317](../adr/ADR-0317-change-settings-and-rules-while-running.md), [ADR-0420](../adr/ADR-0420-connection-and-access-settings.md)). Orewyn's own methods are `orewyn:`; they list the plugins and tell their changes ([ADR-3740](../adr/ADR-3740-orewyns-own-management-methods.md)), start, list and follow backups ([ADR-3742](../adr/ADR-3742-backups-over-the-management-protocol.md)), run and follow pre-generation ([ADR-3744](../adr/ADR-3744-pregeneration-over-management.md)), run the plugin profiler, and list the loaded worlds and change the game rules of any of them ([ADR-3748](../adr/ADR-3748-game-rules-of-every-world-over-management.md)), and send the log to a client that asks, through a bounded queue for each ([ADR-3747](../adr/ADR-3747-follow-the-log-over-management.md)).
- `profiler start` and `stop` report the time, calls, memory and traps of each plugin. It runs in the tick loop and costs one check for each call while off ([ADR-0304](../adr/ADR-0304-the-plugin-profiler.md)).
- One source feeds `--metrics-out` and the OpenTelemetry instruments, which go to the Prometheus endpoint and over OTLP ([ADR-0542](../adr/ADR-0542-metrics-are-opentelemetry-instruments.md)).
- Failing saves and a nearly full disk warn operators, count in the metrics and make a stop exit with status 1 ([ADR-0332](../adr/ADR-0332-warn-operators-of-failing-saves-and-a-full-disk.md)).
- On Unix a generated or imported config file has mode 0600 and a new log file 0640. A start warns of a secret file that other users can read ([ADR-0535](../adr/ADR-0535-owner-only-config-and-logs.md)), also of a cluster key or database. A new cluster database has mode 0600 ([ADR-0628](../adr/ADR-0628-owner-only-cluster-databases.md)). A start also warns of a cluster `ca.key` on an instance, whatever its mode.
- A thread of its own writes the console and the log files, behind a bounded queue; a stop, a crash and the watchdog write out what waits ([ADR-3864](../adr/ADR-3864-a-log-thread-behind-a-bounded-queue.md)).
- One module redacts logs and reports: no secrets and no player addresses ([ADR-0178](../adr/ADR-0178-one-redaction-module.md)).
- RCON runs command lines in the command registry, at operator level 4, as standard input does ([ADR-0179](../adr/ADR-0179-rcon-runs-the-command-registry.md)). Its password has at least 8 characters ([ADR-0248](../adr/ADR-0248-an-rcon-password-has-at-least-8-characters.md)).
- A panic writes a crash report ([ADR-0180](../adr/ADR-0180-crash-reports.md)).
- A watchdog ends a process whose tick has hung past `max-tick-time-ms`, or whose kernel thread panicked, after the thread has saved what it can ([ADR-0330](../adr/ADR-0330-end-a-process-that-no-longer-ticks.md)).

## Versioning

- Contracts use semantic versions. The host links a plugin only to a compatible contract version.
- The internal protocol has a version handshake. An instance speaks every version back to that of the last release, and a link uses the lower of the two current versions ([ADR-0498](../adr/ADR-0498-the-link-speaks-back-to-the-last-release.md)). This permits rolling upgrades, in the [order of the cluster guide](../guides/clusters.md#upgrade-a-cluster) ([ADR-0303](../adr/ADR-0303-a-rolling-upgrade-goes-service-games-proxies.md)).
- Component schemas have versions and migrations. A reload migrates the rows of a component on a copy of its column with the new plugin's `orewyn:lifecycle/migrate` and swaps the result in with the new code, or rolls back ([ADR-0064](../adr/ADR-0064-migrations-on-column-copies.md), [ADR-0066](../adr/ADR-0066-rollback-and-the-reload-budget.md)).
- The plugin compilation cache (`plugins.cache-dir`) holds native code. Only the instance user may write to it; the instance does not use a directory that its group or everyone can write to ([ADR-0065](../adr/ADR-0065-the-precompiled-plugin-cache.md)).
- The host owns all handles, so a reload keeps them valid. A handle to a removed entity returns an error.
- Config files have a schema version.

## Proxy

- The proxy holds the client view: the entity ID map, the loaded chunks, and the cache of encoded packets. It is the edge of a standalone instance over the link ([ADR-0293](../adr/ADR-0293-the-client-view-in-the-proxy.md)). The tags that its clients get come from the game instance, whose data packs change them ([ADR-0826](../adr/ADR-0826-a-game-instance-sends-its-tags-to-the-proxy.md)), and so do the registry entries that its packs and plugins add, from link version 21 ([ADR-2615](../adr/ADR-2615-plugins-add-registry-entries-as-data.md)). What plugins say of the proxy's commands comes with each command tree, from link version 24 ([ADR-3548](../adr/ADR-3548-a-game-instance-tells-the-proxy-who-may-run-its-commands.md)).
- The benchmark measures the CPU and memory of the proxy, and the latency that the proxy hop adds.
- The proxy moves a player between game instances on the same connection: it asks the new one, then takes the client back to configuration ([ADR-0294](../adr/ADR-0294-switching-instances.md)).
- Movement validation stays on the game instance. The proxy forwards movement with the sequence numbers and acknowledgements of the client.
