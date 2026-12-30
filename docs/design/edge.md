# Edge and protocol

## Design (TDD)

Game instances run no Minecraft protocol code. The edge translates between the neutral internal model and each variant. The stable release supports one variant: the latest Java version. Other Java versions and Bedrock come after it as more adapters. Thus Orewyn keeps the neutral model separate from the Java protocol, and generates its codecs from the versioned schema.

Adapters:

- Only enabled variants load. Mapping tables (block states, items, Bedrock runtime IDs) are data, loaded for each enabled variant.
- Build flags can remove an edition from the binary.
- A schema defines each packet layout with a version range. A generator makes one codec for each layout, not for each version.
- Each adapter translates directly to and from the neutral model. There are no translation chains.
- The edge encodes and compresses each update once for each online variant, before encryption. Encryption is per connection. The edge patches per-client entity IDs at send time.
- Java listens on TCP 25565. Bedrock listens on UDP 19132 (RakNet).

```toml
[edge]
java    = ["1.8.9", "1.20.5..latest"]
bedrock = ["latest-2..latest"]
```

Mixed clients in one world (after the stable release):

- The world simulates once, at the newest enabled content level.
- A client that does not have a block or item gets a fallback (the nearest known one). Plugins can override fallbacks.
- A world can set a minimum variant. The proxy then routes older clients to other worlds.
- The world's plugins set the mechanics (combat, movement checks). The client does not.

## The Java adapter

The adapter is the crate `orewyn-edge`, which `orewyn` re-exports as `orewyn::edge`. It speaks Java Edition 26.4.1 (protocol 779). Each state is a type with a method that consumes it and returns the next state ([ADR-0006](../adr/ADR-0006-typestate-connection.md)).

| State | What the instance does |
|---|---|
| Handshake | Reads protocol version, address, port and intent. Refuses transfer unless allowed. Refuses another protocol version with a message that names the supported version. |
| Status | Returns MOTD, version, player counts and favicon. Answers ping with the same payload, then closes. |
| Login | Online: encryption request, shared secret check, session check, AES/CFB8. Offline: offline UUID. Forwarded: a `velocity:player_info` login plugin request, whose signed answer names the player ([ADR-0121](../adr/ADR-0121-one-module-for-velocity-modern-forwarding.md)). Then set compression, login success, wait for acknowledged. |
| Configuration | Known packs, registry data, tags, finish configuration, wait for acknowledgement. Accepts client information and plugin messages. |
| Play | Join packet for a void world with the player as a spectator, the player's own tab-list entry (spectator, listed), "start waiting for chunks", spawn position, player position, keep-alives, and in a world that loads chunks the view centre, chunks in batches paced by the client's `chunk_batch_received` rate and `forget_level_chunk` when a chunk leaves the view ([ADR-0093](../adr/ADR-0093-chunks-to-the-client.md)). A chunk whose block change does not fit in the player's command queue is sent again, whole, once the queue has room. A view centre or a forget that does not fit is sent again. So is a value that the client holds and the kernel can read back, such as the view and simulation distances, the game mode, the difficulty, the command tree, the world border, the weather, the health and the open window: it is read again as it is sent ([ADR-0656](../adr/ADR-0656-held-values-are-due-when-their-send-is-dropped.md)). Any other change of the client's state that does not fit, such as an effect, a respawn, a teleport, a kick or what a plugin showed, is kept and sent in order, and nothing newer goes first. A container lid that opens or closes and a jukebox that starts or stops are kept too, because the client goes on showing them. Other sounds and effects, particles, chat and the like are dropped. A client for which more than 1,024 commands wait is disconnected ([ADR-0659](../adr/ADR-0659-commands-that-cannot-be-told-again-are-kept-in-order.md)). No chunk goes before the view centre and the view distance it belongs to. Sends the other players in the tab list and in view, and takes the sneak key, sprint and glide commands ([ADR-0151](../adr/ADR-0151-player-visibility-and-game-modes.md)). Disconnects with `multiplayer.disconnect.server_shutdown` on shutdown ([ADR-0422](../adr/ADR-0422-settings-of-the-worlds.md)). After a disconnect reason the edge ends its side and reads what the client still sends for up to a second, so a reset does not destroy the reason. A play packet with item data or NBT over 2 MiB ends the connection ([ADR-0154](../adr/ADR-0154-size-budget-for-client-data.md)). |

Rules:

- A packet ID that is not valid in the current state disconnects the client with a reason.
- Every length has a limit. Over a limit, the client is disconnected. A frame has a limit for each state: 8 KiB in handshake, status and login, 64 KiB in configuration, 2 MiB in play.
- Every wait has a timeout, and the way from connect to play has one total deadline (`pre-play-timeout-ms`).
- From an accepted login until play, the login holds one of the `max-players` places. A login that ends before play gives up its own place and nothing else: a player in play stays ([ADR-0350](../adr/ADR-0350-a-login-releases-only-its-own-place.md)).
- An address has a budget of logins a minute (`max-logins-per-address-per-minute`). Over it, a login is refused with a reason before the key exchange. A connection that fails before login is logged at `debug` ([ADR-0619](../adr/ADR-0619-peers-cannot-fill-the-log-or-the-login-table.md)).
- Chat and commands each have a spam limit (`chat-spam-threshold-seconds`, `command-spam-threshold-seconds`, [ADR-2841](../adr/ADR-2841-the-spam-limits-are-config-keys.md)).
- A client in play has a packet budget (`max-packets-per-second`, a burst of 7 seconds). Over it, the client is disconnected with `disconnect.spam`.
- A player has one connection. A second login ends the first with `multiplayer.disconnect.duplicate_login`; the kernel sees the new join and no leave of the old connection after it.
- The rules for every byte from a client are in [security.md](security.md) ([ADR-0116](../adr/ADR-0116-security-standards-and-their-guard-rails.md)).
- The edge sends a disconnect packet with a reason when the state has one, and logs every disconnect.

Keep-alive: the instance sends a keep-alive every 15 seconds (vanilla), the first one 15 seconds after the client enters play ([ADR-0192](../adr/ADR-0192-the-first-keep-alive-waits-an-interval.md)). A client that does not answer within 30 seconds is disconnected with `disconnect.timeout`. Both values are configurable for tests.

Latency ping: in play, a `ping_request` is answered at once with a `pong_response` that holds the same `time`, as in vanilla. The vanilla client sends it while its network charts are open. It counts against the packet budget like any other packet.

## Signed chat

The edge relays signed chat ([ADR-2622](../adr/ADR-2622-signed-chat-is-relayed.md)). The checks are in `orewyn::net::auth::chat`; the packets are in `states/relay`.

- Each connection keeps the chain of its player's chat session, the messages its client has not acknowledged, the 128 signatures its client holds and the count of `player_chat` packets. A move to another instance starts them afresh, as the client does.
- The kernel carries a signature as bytes that it does not read. It sends each reader a line that names its author, or a line without one when a plugin replaced the text.
- The edge sends a player's chat session to a reader before the first message that needs it. A reader that cannot verify a message gets it as `disguised_chat`.
- Mojang's public keys are read at start and once a day, in the background.
- The message argument of a command (`minecraft:message`) is signed too ([ADR-2623](../adr/ADR-2623-command-messages-are-signed.md)). The edge keeps the command tree that its client has, finds the argument in the line with it and checks the signature as for chat. A plugin sends the message on by its ID; the kernel keeps the newest 1024.
- A plugin removes a signed message with `host:chat/moderate` ([ADR-2624](../adr/ADR-2624-plugins-remove-signed-messages.md)). The edge sends `delete_chat` with the whole signature.

## The edge and the kernel

The edge turns Java packets into `orewyn::model` types and talks to the kernel through two bounded queues ([ADR-0027](../adr/ADR-0027-tick-loop-and-channels.md)): players (joined, left) and status requests. The edge answers a status request with its defaults when the queue is full, the kernel is gone or the wait ends. A joined player never depends on a plugin answer. The favicon is a 64 x 64 PNG that the edge turns into a data URL.
