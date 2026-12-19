# Architecture

Loam is one binary. In 0.0.1 it runs a game instance that accepts Java Edition clients and puts them in an empty world.

## Crates

```
loam-server ──> loam-config
     │    └───> loam-net
     └────────> loam-edge ──> loam-protocol (Java packets, generated)
                     ├──────> loam-net
                     └──────> loam-auth
loam-testclient ──> loam-protocol, loam-net
xtask ──> loam-config, loam-protocol (docs); schema/java (codegen)
```

- `loam-protocol` knows Java packets. It has no I/O.
- `loam-net` moves frames of bytes. It knows the Java framing, compression and encryption, but no packet types.
- `loam-auth` checks a player with the session server and returns a neutral profile.
- `loam-edge` runs the Java state machine for one connection, on top of `loam-net` and `loam-protocol`.
- `loam-config` parses the TOML config into typed values.
- `loam-server` wires config, listener and edge together, and handles shutdown.

## Data flow for one connection

1. The listener in `loam-net` accepts a socket, checks the connection limits and hands a `Connection` to the server.
2. The server spawns one task that calls the edge.
3. The edge reads frames, decodes them with the generated codecs of the current state and moves through the states.
4. On any error the edge sends a disconnect with a reason when the state allows it, logs the reason, and ends the task.

## Shared state

There is no global mutable state. The server builds one read-only `Arc` context at start: config, RSA key pair, status data, registry data, and the online player counter (an atomic).
