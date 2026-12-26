# ADR-0322. Waypoints are worked out in the tracking phase

## Context

Vanilla updates a waypoint from inside the code that sets a position. orewyn moves players in the tick and shows the results afterwards ([ADR-0239](ADR-0239-tracking-in-the-tick.md)).

## Decision

The tracking phase keeps, for each pair of a receiver and a waypoint, what the client was last told, and compares it with the players as they are after the tick. The rules for keeping, moving and replacing a connection are vanilla's. The icon of a waypoint is player state, saved in the player's file as vanilla's `locator_bar_icon`.

## Consequences

A client hears at most one change of a waypoint in a tick, where vanilla sends one for each move packet.
