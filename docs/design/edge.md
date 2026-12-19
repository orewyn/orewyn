# The edge

The edge speaks one client protocol. In 0.0.1 that is Java Edition 26.4.1 (protocol 779). It lives in `loam-edge`.

## State machine

Each state is a type with a method that consumes it and returns the next state ([ADR 0007](../adr/0007-typestate-connection.md)).

| State | What the server does |
|---|---|
| Handshake | Reads protocol version, address, port and intent. Refuses transfer unless allowed. Refuses another protocol version with a message that names the supported version. |
| Status | Returns MOTD, version, player counts and favicon. Answers ping with the same payload, then closes. |
| Login | Online: encryption request, shared secret check, session check, AES/CFB8. Offline: offline UUID. Then set compression, login success, wait for acknowledged. |
| Configuration | Known packs, registry data, tags, finish configuration, wait for acknowledgement. Accepts client information and plugin messages. |
| Play | Join packet for a void world, spawn position, player position, "start waiting for chunks", keep-alives. |

## Rules

- A packet ID that is not valid in the current state disconnects the client with a reason.
- Every length has a limit. Over a limit, the client is disconnected.
- Every wait has a timeout.
- The edge sends a disconnect packet with a reason when the state has one, and logs every disconnect.

## Keep-alive

The server sends a keep-alive every 15 seconds (vanilla). A client that does not answer the last keep-alive within 30 seconds is disconnected. Both values are configurable for tests.
