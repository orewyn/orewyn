# ADR-0512. Compasses point at lodestones and at the place of death

## Context

A lodestone compass keeps its target in `lodestone_tracker`. A client draws a recovery compass from the last death location, which only the join and respawn packets carry, and only the kernel reads player data.

## Decision

- The kernel binds the compass and each tick takes the target from carried compasses whose lodestone is gone, as vanilla does. A chunk that is not loaded keeps the target.
- The kernel's first command to a joining player is its last death location. The edge waits for it, at most five seconds, before the join packet, and repeats it in each respawn packet. Any other kind of command before it ends the connection with an error.
- The location is saved as vanilla's `LastDeathLocation`.

## Consequences

A join packet waits for the kernel's next tick. A client that joined without the location learns it at its next respawn.
