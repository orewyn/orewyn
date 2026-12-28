# ADR-0780. Plugins change locator waypoints

## Context

`/waypoint` lists the waypoints of the locator bar and changes their colour and style. The SDK could do neither ([#1737](https://github.com/orewyn/orewyn/issues/1737)). The instance already works the bar out each tick ([ADR-0322](ADR-0322-waypoints-are-worked-out-each-tick.md)), for players only.

## Decision

- `host:players/state.waypoint` gives a player's colour and style, and whether the player is on the bar. It is read from the player's row as of the start of the tick.
- `host:players/change.set-waypoint` replaces colour and style at once. It applies to a dead player too.
- The SDK lists the waypoints by asking for each player who is online. There is no import for the list.

## Consequences

A plugin does what `/waypoint` does. A list costs one call for each player online. A waypoint of another entity needs the instance to show one first.
