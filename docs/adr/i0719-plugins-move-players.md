# i0719. A plugin moves a player to another game instance

Status: accepted

## Context

Behind a proxy only the [`/instance` command](i0268-switching-instances.md) moved a player in play. A plugin could [route a login](i0269-plugins-on-a-proxy.md), but players in play are on game instances, where `transfer` makes them reconnect. A switch also gave the new instance no cookies, because they were [asked for at login only](i0444-cookies-and-transfers.md).

## Decision

- **`host:clients/manage` gets `send-to-instance`** (`ctx.send_to_instance`), for the game instance's plugins. It queues the same `Travel::Switch` as the command, so the proxy asks the new instance first and tells the player when the move cannot be made. The plugin gets no answer: the call fails only for a stale handle or a text that is no instance name. An answer event can be added when a plugin needs one.
- **A switch asks the client for cookies in play.** The edge asks for the names that the new instance's manifests list, waits for every answer and then raises the login with them. So a plugin stores a cookie, moves the player, and reads it there, in one tick. This holds for `/instance` too.
- **A client that does not answer stays.** The wait ends after `handshake-timeout-ms`; the player is told and may be moved again. An answer that nothing asked for is dropped.

## Consequences

- A switch from an instance to one with cookies costs one more round trip.
- A cookie stays the player's claim, as at login: a plugin signs what it must trust.
- On a standalone instance, or a game instance that players join directly, there is no other instance to name, and the player is told so.
