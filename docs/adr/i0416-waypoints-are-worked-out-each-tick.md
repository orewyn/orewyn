# i0416. Waypoints are worked out each tick

Status: accepted. [i1592](i1592-the-locator-bar-looks-only-at-pairs-that-changed.md) replaces its cost: not every pair is worked out in each tick.

## Context

Vanilla keeps a connection for each pair of a receiver and a waypoint, and updates it when either one moves, from inside the code that sets a position. orewyn moves players in the tick and shows the results afterwards ([ADR 0665](0665-tracking-in-the-tick.md)).

## Decision

The tracking phase keeps, for each pair, what the client was last told, and compares it with the players as they are after the tick. The rules for keeping, moving and replacing a connection are vanilla's. The icon of a waypoint is player state, saved in the player's file as vanilla's `locator_bar_icon`.

## Consequences

A client hears at most one change of a waypoint in a tick, where vanilla sends one for each move packet. Nothing hooks into movement, teleports or game rules: whatever changes a position, a stance or a rule shows in the next tick. The cost grows with the square of the players in a world, as vanilla's does when all of them move, and is paid even when none moves.
