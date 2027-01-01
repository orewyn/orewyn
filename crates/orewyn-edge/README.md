<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-edge

Purpose: run the Java Edition connection state machine for one connection: handshake, status, login, configuration and play. `orewyn` re-exports it as `orewyn::edge`, only with its `instance` and `java` features.

Public API:

- `serve(connection, admission, context)`: drives one connection to its end and logs why it ended. One task per connection ([ADR-0007](../../docs/adr/ADR-0007-one-task-per-connection.md)).
- `EdgeContext`: state shared by every connection of an instance (settings, counters, the shutdown token).
- `EdgeSettings`: what the instance maps from its config.
- `chunk_payload(chunk, blocks)`: the `level_chunk_with_light` packet of a chunk before framing, for measurements and tools.
- `ComponentCodec`: item components between vanilla's saved NBT and the packet types ([ADR-0220](../../docs/adr/ADR-0220-component-codec-on-the-packet-types.md)).
- `states/external`: a player of a proxy on a Paper or vanilla instance. The proxy logs in there and then carries the frames ([ADR-0296](../../docs/adr/ADR-0296-external-instances.md)).
- `forwarding`: writes and checks Velocity modern forwarding payloads ([ADR-0121](../../docs/adr/ADR-0121-one-module-for-velocity-modern-forwarding.md)). `Auth::Forwarded` makes the login ask for one.

Layout: `states/` holds one module per protocol state. Each takes `Io<State>` by value and returns the next state's `Io`, so a packet can only be sent in its own state ([ADR-0006](../../docs/adr/ADR-0006-typestate-connection.md)).

Must not depend on: `orewyn` or `orewyn-config` (the instance maps config into `EdgeSettings`), or any crate of the workspace but `orewyn-model`, `orewyn-net`, `orewyn-protocol`, `orewyn-shared` and `orewyn-telemetry`.

The edge reads the persistent worlds from `EdgeSettings::worlds`, lists them in the join packet, and shows a world change with the respawn sequence of [ADR-0032](../../docs/adr/ADR-0032-respawn-sequence-for-a-world-change.md) and a system message.

Login asks the kernel (`EdgeLink::login`) after the session check and disconnects with the reason of a refusal; the tab list header and footer from the join event reach the client.

The move packets become `PlayerMoved` for the kernel (`EdgeLink::moved`); the kernel checks them in worlds with physics ([ADR-0150](../../docs/adr/ADR-0150-movement-validation-behind-the-movement-event.md)).

Chunks to the client (`chunk_wire`, batches paced by the client rate, block entities with the data that vanilla sends, [ADR-0196](../../docs/adr/ADR-0196-what-a-client-sees-of-a-block-entity.md)), the view distance from `EdgeSettings`, and the `ViewCenter`, `Chunks` and `Forget` commands ([ADR-0093](../../docs/adr/ADR-0093-chunks-to-the-client.md)).

Chunk packets: the framed, compressed `level_chunk_with_light` of a chunk is built once and shared by every connection that sends it (`frame_cache.rs`), and a batch leaves in one write. The connection yields after each frame that it builds ([ADR-3574](../../docs/adr/ADR-3574-a-batch-yields-between-the-frames-it-builds.md)). A chunk behind an `Arc` never changes, so its address names its content while the cache holds a weak pointer to it. The packet carries no sky light for the open sky above the terrain, as the vanilla server sends none, a light update sends every changed layer, a chunk that a client holds is dropped there before it is sent again, and the block counts of a chunk section are counted a word at a time ([ADR-0183](../../docs/adr/ADR-0183-the-chunk-packet-leaves-out-the-open-sky.md)).

The resource pack of `EdgeSettings` is offered in configuration after the code of conduct, and the player waits there until their client is done with it ([ADR-0305](../../docs/adr/ADR-0305-the-resource-pack-of-an-instance.md)).

Security ([standards](../../docs/design/security.md), [ADR-0116](../../docs/adr/ADR-0116-security-standards-and-their-guard-rails.md)): `throttle` holds the login budget of each address, `rate` the packet budget of a connection in play, `sessions` keeps one connection for each player and ends the earlier one on a second login, `states/login/slot.rs` frees a player's place when a login does not reach play, and `driver` gives the way to play one deadline.
