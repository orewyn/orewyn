# Failure handling, security, versioning and the proxy

## Failure handling

| Failure | Detection | Effect | Recovery |
|---|---|---|---|
| Plugin trap | Wasmtime trap | That plugin copy only | New copy, restore from the last save. Disable after repeated traps. |
| Native foundation panic | Panic | The game instance | Restart the instance. Players reconnect, or the proxy moves them. |
| Game instance crash | Proxy health check, lost link | Players on that instance | The proxy moves players to another instance or a holding world, if one exists. |
| Proxy crash | Lost connections | Clients on that proxy | Clients reconnect to another proxy. Run 2 or more proxies behind a load balancer. |
| Cluster service outage | Call errors | Cluster-scope calls | Calls return errors. The game continues. Writes go to an outbox and retry. |

- The host saves world, components and plugin state at one tick boundary. A save is complete or it is not used.
- Outbox writes have sequence IDs. A repeated write has no effect.

## Security

- Game instances accept links only from proxy instances of the same cluster. Links use mTLS with cluster certificates.
- The proxy signs each player identity. The signature includes a nonce and a timestamp. Game instances refuse a repeated or old signature.
- Velocity-compatible forwarding to external instances uses a shared secret.
- Plugins run in a sandbox. They get only the host imports that their manifest permissions grant.
- A third-party native foundation runs only if the admin approves it. It is not in the sandbox.

## Operator tools

- Metrics, RCON and crash reports are described in the [operations guide](../guides/operations.md). Metrics and RCON are off by default and bind to localhost.
- One source feeds `--metrics-out` and the Prometheus endpoint ([ADR 0170](../adr/0170-one-metrics-source-and-a-prometheus-endpoint.md)).
- One module redacts logs and reports: no secrets and no player addresses ([ADR 0171](../adr/0171-one-redaction-module.md)).
- RCON hands command lines to an executor that the command tree will implement ([ADR 0172](../adr/0172-rcon-and-the-command-executor-seam.md)).
- A panic writes a crash report ([ADR 0173](../adr/0173-crash-reports.md)).

## Versioning

- Contracts use semantic versions. The host links a plugin only to a compatible contract version.
- The internal protocol has a version handshake. Instances support the current version and the previous version. This permits rolling upgrades.
- Component schemas have versions and migrations. A reload migrates the rows of a component on a copy of its column with the new plugin's `loam:lifecycle/migrate` and swaps the result in with the new code, or rolls back ([ADR 0081](../adr/0081-migrations-on-column-copies.md), [ADR 0083](../adr/0083-rollback-and-the-reload-budget.md)).
- The plugin compilation cache (`plugins.cache-dir`) holds native code. Only the instance user may write to it ([ADR 0082](../adr/0082-the-precompiled-plugin-cache.md)).
- The host owns all handles, so a reload keeps them valid. A handle to a removed entity returns an error.
- Config files have a schema version.

## Proxy

- The proxy holds the client view: the entity ID map, the loaded chunks, and the cache of encoded packets.
- The benchmark measures the CPU and memory of the proxy, and the latency that the proxy hop adds.
- Movement validation stays on the game instance. The proxy forwards movement with the sequence numbers and acknowledgements of the client.
