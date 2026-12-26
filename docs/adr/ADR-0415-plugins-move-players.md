# ADR-0415. A plugin moves a player to another game instance

## Context

Behind a proxy, `transfer` makes a player reconnect, and a switch must carry the cookies that the new instance's plugins read.

## Decision

- `host:clients/manage` has `send-to-instance` (`ctx.send_to_instance`), for the game instance's plugins. It queues the same `Travel::Switch` as the `/instance` command ([ADR-0294](ADR-0294-switching-instances.md)), so the proxy asks the new instance first and tells the player when the move cannot be made.
- The plugin gets no answer: the call fails only for a stale handle or a text that is no instance name.
- A switch asks the client for cookies in play ([ADR-0343](ADR-0343-cookies-and-transfers.md)). The edge asks for the names that the new instance's manifests list, waits for every answer and then raises the login with them, also for `/instance`. A plugin can store a cookie, move the player and read it there, in one tick.
- A client that does not answer stays. The wait ends after `handshake-timeout-ms`; the player is told and may be moved again. An answer that nothing asked for is dropped.

## Consequences

- A switch to an instance with cookies costs one more round trip.
- A cookie stays the player's claim: a plugin signs what it must trust.
- With no other instance to name, as on a standalone instance, the player is told so.
