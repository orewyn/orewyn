# Failure handling, security, versioning and the proxy

## Failure handling

| Failure | Detection | Effect | Recovery |
|---|---|---|---|
| Plugin trap | Wasmtime trap | That plugin copy only | New copy, restore from the last save. Disable after repeated traps, unless a world uses the plugin ([plugins](plugins.md)). |
| A chunk step of a generator fails | The step returns an error or traps | That chunk, and those that need it | Tried again at once, then after 1 second, doubling to 1 minute. The third failure in a row raises `orewyn::alert`. |
| A plugin that a world needs does not load | The start | The instance | The start stops with an error that names the plugin. |
| Native plugin panic or hung tick | Panic, or the watchdog | The game instance | The process exits with status 1 and the service manager restarts it. Players reconnect, or the proxy moves them. |
| Game instance crash or hang | The link ends, at once or after 30 seconds of silence | Players on that instance | The proxy moves players to another instance, in the order of `cluster.fallback`, on the same connection ([ADR i0279](../adr/i0279-players-of-a-lost-instance-move.md)). |
| Game instance stops cleanly | It says so on the link | Players on that instance | The proxy moves them first, in the same order, and sends it no new players; then the instance stops ([ADR i1220](../adr/i1220-a-stopping-instance-drains.md)). |
| Proxy crash | Lost connections | Clients on that proxy | Clients reconnect to another proxy. Run 2 or more proxies behind a load balancer. The newest login of a player wins across them ([ADR i0280](../adr/i0280-the-newest-login-wins-across-proxies.md)). |
| Proxy stop | The process is told to stop | Clients on that proxy | With `cluster.transfer-to`, the proxy sends the players in play to another proxy ([ADR i1227](../adr/i1227-a-stopping-proxy-transfers-its-players.md)). Without it they are disconnected. |
| Cluster service outage | Call errors | Cluster-scope calls | Calls return errors. The game continues. Writes go to an outbox and retry. |

- The host saves the worlds, with the entities, components and plugin data in them, at one tick boundary. A save is complete or it is not used. The memory of plugins and their timers are not saved, so a restart loses them, and a backup does not hold them ([ADR i1165](../adr/i1165-backups-hold-only-what-a-restart-keeps.md)).
- Writes to the service instance go through the outbox of a game instance, a file, so they also survive its restart. Outbox writes have sequence IDs. A repeated write has no effect, and writes arrive in order ([ADR i0278](../adr/i0278-outbox.md)).
- A game instance claims data that has one writer and releases it after its last write. A new holder gets a higher epoch, so late writes of an earlier one are refused ([ADR i1093](../adr/i1093-the-service-hands-a-key-to-one-instance.md)).
- A game instance with a service claims each player before they join, saves them to the service and releases them after they leave, so they keep their inventory, position, advancements and statistics on every instance. A join that cannot claim is refused ([ADR i1094](../adr/i1094-a-game-instance-holds-its-players.md), [ADR i1095](../adr/i1095-advancements-and-statistics-in-the-player-file.md)).

## Security

The threat model, the rules and the check behind each rule are in [security.md](security.md). The points below are the cluster's part of it.

- Game instances accept links only from proxy instances of the same cluster, and a service instance only from game instances of it. Links use mTLS with cluster certificates, which carry the instance's name and role ([ADR 0164](../adr/0164-cluster-certificates.md)).
- The proxy signs each player identity with the key of its certificate. The token includes a nonce, a timestamp and the receiving instance. Game instances refuse a repeated or old token ([ADR 0163](../adr/0163-signed-identity-tokens.md), [ADR i0266](../adr/i0266-signed-player-identity.md)).
- Every length on the link has a limit, its queues are bounded and its waits time out ([ADR 0194](../adr/0194-link-framing-versions-and-backpressure.md)). The link port belongs on a private network.
- Cluster certificates have no revocation. A leaked key needs a new CA.
- A proxy logs in to an external instance itself and then carries the packets ([ADR i0271](../adr/i0271-external-instances.md)). The instance runs with `online-mode=false`, so only the proxy may reach it. Paper can take who the player is by forwarding ([ADR i0272](../adr/i0272-forwarding-to-external-instances.md)).
- Velocity-compatible forwarding uses a shared secret, in both directions: to external instances, and to a standalone instance that accepts players from a proxy ([guide](../guides/velocity.md)). Its payload is signed but has no nonce or timestamp, so it is weaker than orewyn's own identity: only the proxy may reach such an instance.
- An instance that accepts forwarding refuses every login without a valid answer, and never logs the secret ([ADR 0166](../adr/0166-accepting-forwarding-in-a-standalone-instance.md)). The secret has at least 12 bytes ([ADR i1182](../adr/i1182-a-forwarding-secret-has-at-least-12-bytes.md)).
- Plugins run in a sandbox. They get only the host imports that their manifest permissions grant.
- A third-party native plugin runs only if the admin approves it. It is not in the sandbox.

## Operator tools

- On a terminal the console is a line editor with history and completion from the command registry; the log prints above its prompt ([ADR 0690](../adr/0690-the-console-is-a-line-editor.md)).
- Metrics, RCON and crash reports are described in the [operations guide](../guides/operations.md). Metrics and RCON are off by default and bind to localhost.
- The [Query protocol](../guides/operations.md#query) is off by default, binds to localhost, and answers from the edge, never from a tick ([ADR 0700](../adr/0700-the-query-listener.md)).
- The vanilla management protocol is served on its own listener, off by default, on localhost, with TLS. One table of methods makes both the dispatch and `rpc.discover`, and each call reaches the kernel as a recorded input ([ADR 0697](../adr/0697-the-management-protocol.md)). Its notifications of the access lists come from the store that all commands use ([ADR i0404](../adr/i0404-players-and-access-lists-over-management.md)). It saves, stops and messages the instance, and is served from before the worlds load until after the last save ([ADR i0405](../adr/i0405-save-stop-message-and-follow-over-management.md)). It reads and changes the game rules of the default world's save and ten settings. A changed setting lasts until the instance stops and is never written to the config file; a game instance does not serve the settings of the server list, transfers or view distance ([ADR i0406](../adr/i0406-change-settings-and-rules-while-running.md), [ADR i0778](../adr/i0778-connection-and-access-settings.md)).
- `profiler start` and `stop` report the time, calls, memory and traps of each plugin. It runs in the tick loop and costs one check for each call while off ([ADR i0285](../adr/i0285-the-plugin-profiler.md)).
- One source feeds `--metrics-out` and the OpenTelemetry instruments, which go to the Prometheus endpoint and over OTLP ([ADR i1459](../adr/i1459-metrics-are-opentelemetry-instruments.md)).
- Failing saves and a nearly full disk warn operators, count in the metrics and make a stop exit with status 1 ([ADR i0429](../adr/i0429-warn-operators-of-failing-saves-and-a-full-disk.md)).
- On Unix a generated or imported config file has mode 0600 and a new log file 0640. A start warns of a secret file that other users can read ([ADR i1428](../adr/i1428-owner-only-config-and-logs.md)).
- One module redacts logs and reports: no secrets and no player addresses ([ADR 0251](../adr/0251-one-redaction-module.md)).
- RCON runs command lines in the command registry, at operator level 4, as standard input does ([ADR 0252](../adr/0252-rcon-runs-the-command-registry.md)). Its password has at least 8 characters ([ADR 0691](../adr/0691-an-rcon-password-has-at-least-8-characters.md)).
- A panic writes a crash report ([ADR 0253](../adr/0253-crash-reports.md)).
- A watchdog ends a process whose tick has hung past `max-tick-time-ms`, or whose kernel thread panicked, after the thread has saved what it can ([ADR i0427](../adr/i0427-end-a-process-that-no-longer-ticks.md)).

## Versioning

- Contracts use semantic versions. The host links a plugin only to a compatible contract version.
- The internal protocol has a version handshake. An instance speaks every version back to that of the last release, and a link uses the lower of the two current versions ([ADR i1254](../adr/i1254-the-link-speaks-back-to-the-last-release.md)). This permits rolling upgrades, in the [order of the cluster guide](../guides/clusters.md#upgrade-a-cluster) ([ADR i0281](../adr/i0281-a-rolling-upgrade-goes-service-games-proxies.md)).
- Component schemas have versions and migrations. A reload migrates the rows of a component on a copy of its column with the new plugin's `orewyn:lifecycle/migrate` and swaps the result in with the new code, or rolls back ([ADR 0081](../adr/0081-migrations-on-column-copies.md), [ADR 0083](../adr/0083-rollback-and-the-reload-budget.md)).
- The plugin compilation cache (`plugins.cache-dir`) holds native code. Only the instance user may write to it; the instance does not use a directory that its group or everyone can write to ([ADR 0082](../adr/0082-the-precompiled-plugin-cache.md)).
- The host owns all handles, so a reload keeps them valid. A handle to a removed entity returns an error.
- Config files have a schema version.

## Proxy

- The proxy holds the client view: the entity ID map, the loaded chunks, and the cache of encoded packets. It is the edge of a standalone instance over the link ([ADR i0267](../adr/i0267-the-client-view-in-the-proxy.md)).
- The benchmark measures the CPU and memory of the proxy, and the latency that the proxy hop adds.
- The proxy moves a player between game instances on the same connection: it asks the new one, then takes the client back to configuration ([ADR i0268](../adr/i0268-switching-instances.md)).
- Movement validation stays on the game instance. The proxy forwards movement with the sequence numbers and acknowledgements of the client.
