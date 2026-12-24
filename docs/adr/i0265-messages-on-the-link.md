# i0265. The messages between a proxy and a game instance

Status: accepted

## Context

The [link](0193-the-link-crate.md) moves opaque bytes. A proxy runs the edge and a game instance runs the kernel, so what the two exchange in one process through `model::link` has to cross it. A cluster upgrades one instance at a time, so a release reads the messages of the one before.

## Decision

- **The messages are the model's types.** `instance::protocol` has two enums, `ToGame` and `ToProxy`, made of the types that the edge and the kernel already share. There is no second set of message types.
- **The encoding is `MessagePack` with named fields** (`rmp-serde`, a new dependency). Named fields let a version pass over a field that it does not know and fill one that is missing with its default, which covers most changes between two releases. A format that is not self-describing, such as postcard, would need both encodings kept for every change, and cannot read the types that skip empty fields. JSON would write a chunk's bytes as a list of numbers in text.
- **A chunk travels as the bytes of `orewyn_shared::world::codec`.** They hold what a client is shown; falling blocks and point of interest tickets stay with the game instance. A view goes in messages of at most 16 chunks.
- **The link is a second transport behind `model::link`.** The proxy gives an `EdgeLink` for each linked game instance (`Proxy::game`), so the edge runs unchanged on either. The game instance feeds its own `EdgeLink`.
- **The game instance trusts the proxy for who a player is, and for nothing more that it can check.** It sets the operator level from its own `ops.json`, drops numbers that are not finite, and lets only the stay that joined last speak for a player. The proxy signs each identity ([ADR i0266](i0266-signed-player-identity.md)).
- **Backpressure is per player.** On the game instance a full link fills each player's command queue, and the kernel holds back as for a slow client. On the proxy a player may have 32 MiB and 4,096 commands waiting; past that they are dropped, so no other player waits for them.
- **Version 1** is the first set of messages: no release sent any before.

## Consequences

- A new field needs `#[serde(default)]`. A new variant or a changed type needs a new version, and the previous encoding until the one after.
- The command types of the model are now part of the wire format, so changing one is a change to the protocol.
- A proxy gets no registries, worlds or item data yet: those come with its client view ([#267](https://github.com/orewyn/orewyn/issues/267)).
- Console, RCON, management, HTTP and the answers of host services stay inside the game instance.
