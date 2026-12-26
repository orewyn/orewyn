# ADR-0577. The locator bar looks only at pairs that changed

## Context

Going through every pair of players each tick is too slow. A flag set by every change that the bar depends on would leave a client with old data wherever a change forgets it.

## Decision

- The kernel keeps each player as the locator bar saw it in the last tick: world, position, what hides it, spectator, icon, and whether its world has the bar on. This state is compared, and nothing hooks into the code that changes it.
- A pair is looked at when the state changed for one of its two players, when a player joined or left, when the view distance changed, or when a plugin changed whom the receiver sees. It is also looked at while the target that was told does not stay: a chunk or a direction of a source whose chunk the receiver has in view.
- What each client was told is a table indexed by the places of the players.

## Consequences

A new input of what a client is told must go into the compared state, or the bar keeps old data. The table grows with the square of the players of the instance, 16 bytes a pair.
