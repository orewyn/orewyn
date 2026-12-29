# ADR-2898. Plugins list the players who are online

## Context

A plugin that wanted the players with their names and places had to declare a query and decode the bytes of `host:player/profile` and `host:player/position` by hand. Paper has `getOnlinePlayers`, `getPlayer`, `getNearbyPlayers` and audiences.

## Decision

A host contract `host:players/read` answers every player who is online in one call: handle, name, UUID, world, position and rotation, ordered by name. It needs the permission `host:players/read`, the one that the same facts need as components. The SDK finds a player by name or UUID, and sends a message to all, to a world or to those near a point by calling the message of one player for each.

## Consequences

The list holds the players of this instance, as the last tick left them. Each call copies every player, so a plugin that needs it often calls it once and filters. A message to many players is one host call for each.
