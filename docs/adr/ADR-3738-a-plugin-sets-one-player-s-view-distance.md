# ADR-3738. A plugin sets one player's view distance, up to a configured limit

## Context

A small arena, a slow connection or a builder wants another view distance than the instance has. A longer one loads (2n+1)² chunks for the player, so a plugin alone must not choose the cost without bound.

## Decision

`host:clients/manage` has `set-view-distance` and `reset-view-distance`, and `host:clients/read` has `view-distance`. An ask is 2 to 32 chunks and is cut to `plugin-limits.view-distance`, by default 16. It lasts until the plugin takes it back or stops, or the player leaves the instance. Of several plugins, the last one to ask holds.

The client is told the ask, or else `worlds.view-distance`. It is streamed at most its own setting of that, as vanilla streams. This holds for every player, with or without an ask. A chunk is loaded for the longest distance of the players who stand in the viewer's chunk.

## Consequences

- The default limit of 16 lets a plugin make one player cost 1089 chunks, about 2.5 times the cost at the default distance of 10. The six questions of [security](../design/security.md#before-you-merge-a-change): the input is one number of a plugin that has `host:clients/manage`, refused outside 2 to 32; the bound is the limit for each player, at most `max-players` players, and one ask for each plugin and player; only the plugin takes back its ask; it gives no authority but memory and bandwidth within the limit; nothing is logged; the default is 16, not the format's 32.
- A client that sets a shorter distance than the instance's now gets fewer chunks.
- `plugin-limits.view-distance` does not limit `worlds.view-distance`, which the operator chooses.
- The locator bar and the simulation distance do not follow a player's view distance.
