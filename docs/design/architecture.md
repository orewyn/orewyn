# Architecture

## Cluster architecture (TDD)

Proxy instances hold all client connections and all protocol code. Game instances run worlds and plugins, and use only the internal protocol.

- A cluster with more than one game instance needs one or more proxy instances.
- A cluster with one game instance can operate without a proxy. The edge then runs in the game instance.
- A proxy can route players to external instances. It uses the Java protocol for them.
- Game instances hand over players at shard borders (sharding only).
- A service instance keeps the data that the instances share, behind the internal trait `ServiceStorage`, which no plugin can provide ([ADR i1175](../adr/i1175-only-generation-is-a-plugin-engine-contract.md)). Game instances dial it ([ADR i0274](../adr/i0274-service-instance-and-its-storage.md)) and write to it through their outbox ([ADR i0278](../adr/i0278-outbox.md)). The service hands a key to one game instance at a time, with an epoch that fences off earlier holders ([ADR i1093](../adr/i1093-the-service-hands-a-key-to-one-instance.md)). Player data of game instances with a service is kept there, with advancements and statistics ([ADR i1094](../adr/i1094-a-game-instance-holds-its-players.md), [ADR i1095](../adr/i1095-advancements-and-statistics-in-the-player-file.md)).
- Each plugin declares its roles: game, proxy, service, or more than one. An instance loads the plugins of its role, and a proxy raises the login event only ([ADR i0269](../adr/i0269-plugins-on-a-proxy.md)). The service instance runs the providers of cluster-scope contracts, which the game instances call over the link ([ADR i1075](../adr/i1075-cluster-providers-run-on-the-service-instance.md)).

## Core

The core holds only what every game needs. [What the core is](core.md) says where each behaviour belongs.

| Area | Core responsibility |
|---|---|
| Network | TCP listener (Java), framing, compression, encryption. After the stable release: UDP RakNet listener (Bedrock). |
| Auth | Java: encrypted login and Mojang session check. Bedrock (after the stable release): Xbox Live login chain. Offline mode for development only. |
| Identity | One cluster identity for each player. A core contract links a Java account and a Bedrock account. |
| Edge | Adapters, client view (entity IDs, sent chunks, keep-alives), routing. |
| Registries | Block states, items, biomes, dimension types. Data comes from the vanilla data generator. |
| Kernel | Entity and component store, tick scheduler, event bus, contract registry, job pool. |
| Plugin host | Load, link, isolate, time-limit and reload plugins. |
| Internal protocol | Link between proxy and game instances. It carries a signed player identity. |

Rules:

- Plugins cannot change authentication. Plugins can add login checks (ban, whitelist, queue) in the login event.
- Plugins do not send raw packets by default. Raw packet access is a privileged option for each edition.
- With no plugins, a player can join an empty world and stay connected.

## Crates and modules

The workspace has four crates: `orewyn` (the instance and the tools), `orewyn-sdk`, `orewyn-shared` and `orewyn-macros` ([ADR i0313](../adr/i0313-four-crates.md)). The names below with `::` are modules of `orewyn`.

## Modules of the protocol and status milestone

In that milestone there is one game instance with the edge inside it, one variant (Java 26.4.1) and no plugins.

```
orewyn ──> orewyn::config
     │    └───> orewyn::net
     └────────> orewyn::edge ──> orewyn::protocol (Java packets, generated)
                     └──────> orewyn::net (and its module auth)
orewyn::tools::testclient ──> orewyn::protocol, orewyn::net
xtask (a binary of orewyn) ──> orewyn::config, orewyn::protocol (docs); schema/java (codegen)
```

- `orewyn::protocol` knows Java packets. It has no I/O.
- `orewyn::net` moves frames of bytes. It knows Java framing, compression and encryption, but no packet types.
- `orewyn::net::auth` checks a player with the session server and returns a neutral profile. It was the crate `orewyn-auth` until [ADR i0313](../adr/i0313-four-crates.md).
- `orewyn::edge` is the Java adapter: the state machine for one connection, on top of `orewyn::net` and `orewyn::protocol`.
- `orewyn::config` parses the TOML config into typed values.
- `orewyn` is the instance binary. It wires config, listener and edge together, and handles shutdown.

## Modules added for instance plugins

```
orewyn ──> orewyn::plugin::host ──> orewyn::kernel ──> orewyn::plugin::contracts
                    │              ├────────> orewyn::model
                    ├────────> orewyn::plugin    └─> orewyn::plugin
                    └────────> Wasmtime
orewyn::edge ──────> orewyn::model
orewyn_shared::guest (generated bindings; plugins under test/plugins/ depend on it)
```

- `orewyn::model` holds neutral types. The edge turns Java packets into them and the kernel never sees anything else.
- `orewyn::kernel` owns the store, the 20 TPS tick loop and the plugin scheduler. It talks to the edge through bounded channels and to plugins through the `PluginInstance` trait.
- `orewyn::plugin` parses manifests, resolves toggles and the dependency graph.
- `orewyn::plugin::host` is the only module that uses Wasmtime.
- `orewyn::plugin::contracts` holds the generated contract traits and the registry.
- The layering rules are checked by `cargo xtask check` ([ADR 0024](../adr/0024-plugin-host-crate-layout.md)), between crates and between the modules of `orewyn` ([ADR i0313](../adr/i0313-four-crates.md)).

## Data flow for one connection

1. The listener in `orewyn::net` accepts a socket, checks the connection limits and hands over a `Connection`.
2. The instance spawns one task that calls the edge.
3. The edge reads frames, decodes them with the generated codecs of the current state and moves through the states.
4. On any error the edge sends a disconnect with a reason when the state allows it, logs the reason, and ends the task.

The edge queues what a client does and unparks the kernel thread, which applies it at once or between two steps of the running tick ([ADR i1602](../adr/i1602-actions-apply-when-they-arrive.md)).

There is no global mutable state. The instance builds one read-only `Arc` context at start: settings, the session service client, status data, registry data, and the online player counter (an atomic). Each online login makes its own X25519 key pair ([ADR 0018](../adr/0018-login-key-exchange.md)).

## The link between instances

`orewyn::net::link` carries opaque messages between two instances of a cluster: mTLS, version handshake, framing, limits and backpressure, plus the cluster certificates and the signed identity tokens. It knows no message meaning and depends on no other orewyn crate ([ADR 0193](../adr/0193-the-link-crate.md)). The internal protocol of the proxy (`orewyn::instance::protocol`, [ADR i0265](../adr/i0265-messages-on-the-link.md)) carries what the edge and the kernel exchange; the cluster services and the proxy pair put their messages on it. `orewyn` uses it for the `certs` command and for the links of the [instance modes](../adr/i0264-instance-modes.md): a proxy dials each game instance of its config, a game instance accepts links from proxies only, and a [service instance](../adr/i0274-service-instance-and-its-storage.md) accepts links from the game instances that dial it. A proxy runs the same edge as a standalone instance over the link, so the client view lives in the proxy ([ADR i0267](../adr/i0267-the-client-view-in-the-proxy.md)), one edge for each game instance, between which a connection [can move](../adr/i0268-switching-instances.md).
