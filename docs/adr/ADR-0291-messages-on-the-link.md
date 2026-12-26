# ADR-0291. The messages between a proxy and a game instance

## Context

A proxy runs the edge and a game instance runs the kernel, so what the two exchange in one process through `model::link` has to cross the link. A cluster upgrades one instance at a time.

## Decision

- **The messages are the model's types.** `instance::protocol` has two enums, `ToGame` and `ToProxy`, made of the types that the edge and the kernel share. There is no second set of message types.
- **The encoding is `MessagePack` with named fields** (`rmp-serde`), so a version passes over a field that it does not know and fills a missing one with its default. A new field needs `#[serde(default)]`; a new variant or a changed type needs a new link version ([ADR-0498](ADR-0498-the-link-speaks-back-to-the-last-release.md)).
- **A chunk travels as the bytes of `orewyn_shared::world::codec`.** They hold what a client is shown; falling blocks and point of interest tickets stay with the game instance. A view goes in messages of at most 16 chunks.
- **The link is a second transport behind `model::link`.** The proxy gives an `EdgeLink` for each linked game instance (`Proxy::game`), so the edge runs unchanged on either.
- **The game instance trusts the proxy for who a player is, and for nothing more that it can check.** It sets the operator level from its own `ops.json`, drops numbers that are not finite, and lets only the stay that joined last speak for a player. The proxy signs each identity ([ADR-0292](ADR-0292-signed-player-identity.md)).
- **Backpressure is per player.** On the game instance a full link fills each player's command queue, and the kernel holds back as for a slow client. On the proxy a player may have 32 MiB and 4,096 commands waiting; past that they are dropped, so no other player waits for them.

## Consequences

- The command types of the model are part of the wire format, so changing one is a change to the protocol.
- Console, RCON, management, HTTP and the answers of host services stay inside the game instance.
