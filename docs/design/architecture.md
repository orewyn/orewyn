# Architecture

## Cluster architecture (TDD)

Proxy instances hold all client connections and all protocol code. Game instances run worlds and plugins, and use only the internal protocol.

- A cluster with more than one game instance needs one or more proxy instances.
- A cluster with one game instance can operate without a proxy. The edge then runs in the game instance.
- A proxy can route players to external instances. It uses the Java protocol for them.
- Game instances hand over players at shard borders (sharding only).
- A service instance keeps the data that the instances share, behind the internal trait `ServiceStorage`, which no plugin can provide ([ADR-0479](../adr/ADR-0479-only-generation-is-a-plugin-engine-contract.md)). Game instances dial it ([ADR-0299](../adr/ADR-0299-service-instance-and-its-storage.md)) and write to it through their outbox ([ADR-0300](../adr/ADR-0300-outbox.md)). The service hands a key to one game instance at a time, with an epoch that fences off earlier holders ([ADR-0457](../adr/ADR-0457-the-service-hands-a-key-to-one-instance.md)). Player data of game instances with a service is kept there, with advancements and statistics ([ADR-0458](../adr/ADR-0458-a-game-instance-holds-its-players.md), [ADR-0459](../adr/ADR-0459-advancements-and-statistics-in-the-player-file.md)).
- Each plugin declares its roles: game, proxy, service, or more than one. An instance loads the plugins of its role, and a proxy raises the login event only ([ADR-0295](../adr/ADR-0295-plugins-on-a-proxy.md)). The service instance runs the providers of cluster-scope contracts, which the game instances call over the link ([ADR-0455](../adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)).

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
| Plugin host | Load, link, isolate, time-limit and reload plugins. Plugins run on threads of their own, each lane with an inbox, and the tick waits for their answers ([ADR-0790](../adr/ADR-0790-plugins-run-on-threads-with-inboxes.md)). |
| Internal protocol | Link between proxy and game instances. It carries a signed player identity. |

Rules:

- Plugins cannot change authentication. Plugins can add login checks (ban, whitelist, queue) in the login event.
- Plugins do not send raw packets by default. Raw packet access is a privileged option for each edition.
- With no plugins, a player can join an empty world and stay connected.

## Crates and modules

A concern of the instance is a crate of its own, so that an edit rebuilds little ([ADR-0693](../adr/ADR-0693-a-crate-for-each-concern.md)). `orewyn` holds the binaries and what has not moved yet, and re-exports each crate under the path that its module had: `orewyn::telemetry` is the crate `orewyn-telemetry`. `orewyn::net` is the crate `orewyn-net`, and `orewyn::tools::testclient` is the crate `orewyn-testclient`. The names below with `::` are those paths. Plugins build on `orewyn-sdk`, `orewyn-shared` and `orewyn-macros`. `orewyn-shared` and `orewyn-model` build on `orewyn-nbt`, which holds NBT.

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
- `orewyn::net::auth` checks a player with the session server and returns a neutral profile. It was the crate `orewyn-auth` until [ADR-0312](../adr/ADR-0312-four-crates.md).
- `orewyn::edge` (the crate `orewyn-edge`) is the Java adapter: the state machine for one connection, on top of `orewyn::net` and `orewyn::protocol`.
- `orewyn::config` parses the TOML config into typed values.
- `orewyn` is the instance binary. It wires config, listener and edge together, and handles shutdown.

## Modules added for instance plugins

```
orewyn ──> orewyn::plugin::host ──> orewyn::kernel ──> orewyn::plugin::contracts
                    │              ├────────> orewyn::model
                    ├────────> orewyn::plugin    └─> orewyn::plugin
                    └────────> Wasmtime
orewyn::edge ──────> orewyn::model
orewyn_shared::guest (bindings generated at build time; plugins under test/plugins/ depend on it)
```

- `orewyn::model` holds neutral types. The edge turns Java packets into them and the kernel never sees anything else.
- `orewyn::kernel` owns the store, the 20 TPS tick loop and the plugin scheduler. It talks to the edge through bounded channels and to plugins through the `PluginInstance` trait. Each call to a plugin is a message with an answer, which the slot of the plugin sends ([ADR-0661](../adr/ADR-0661-a-call-to-a-plugin-is-a-message.md)).
- `orewyn::plugin` parses manifests, resolves toggles and the dependency graph.
- `orewyn::plugin::host` (the crate `orewyn-host`) is the only crate that ships Wasmtime; `cargo xtask check` holds it by manifest.
- `orewyn::plugin::contracts` holds the generated contract traits and the registry.
- The layering rules are checked by `cargo xtask check` ([ADR-0022](../adr/ADR-0022-plugin-host-crate-layout.md)), between crates and between the modules of `orewyn` ([ADR-0693](../adr/ADR-0693-a-crate-for-each-concern.md)).

## Data flow for one connection

1. The listener in `orewyn::net` accepts a socket, checks the connection limits and hands over a `Connection`.
2. The instance spawns one task that calls the edge.
3. The edge reads frames, decodes them with the generated codecs of the current state and moves through the states.
4. On any error the edge sends a disconnect with a reason when the state allows it, logs the reason, and ends the task.

The edge queues what a client does and unparks the kernel thread, which applies it at once or between two steps of the running tick ([ADR-0582](../adr/ADR-0582-actions-apply-when-they-arrive.md)).

There is no global mutable state. The instance builds one read-only `Arc` context at start: settings, the session service client, status data, registry data, and the online player counter (an atomic). Each online login makes its own X25519 key pair ([ADR-0017](../adr/ADR-0017-login-key-exchange.md)).

## The link between instances

`orewyn::net::link` carries opaque messages between two instances of a cluster: mTLS, version handshake, framing, limits and backpressure, plus the cluster certificates and the signed identity tokens. It knows no message meaning and depends on no other Orewyn crate ([ADR-0145](../adr/ADR-0145-the-link-crate.md)). The internal protocol of the proxy (`orewyn::instance::protocol`, [ADR-0291](../adr/ADR-0291-messages-on-the-link.md)) carries what the edge and the kernel exchange; the cluster services and the proxy pair put their messages on it. `orewyn` uses it for the `certs` command and for the links of the [instance modes](../adr/ADR-0290-instance-modes.md): a proxy dials each game instance of its config, a game instance accepts links from proxies only, and a [service instance](../adr/ADR-0299-service-instance-and-its-storage.md) accepts links from the game instances that dial it. A proxy runs the same edge as a standalone instance over the link, so the client view lives in the proxy ([ADR-0293](../adr/ADR-0293-the-client-view-in-the-proxy.md)), one edge for each game instance, between which a connection [can move](../adr/ADR-0294-switching-instances.md).
