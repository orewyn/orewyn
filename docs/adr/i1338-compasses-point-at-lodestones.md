# i1338. Compasses point at lodestones and at the place of death

Status: accepted

## Context

A compass bound to a lodestone keeps its target in the `lodestone_tracker` component. A recovery compass is drawn by the client from the last death location, which only the join and respawn packets carry. The edge sent the join packet before it had heard anything from the kernel, which alone reads the player data.

## Decision

- The kernel binds the compass and, each tick, takes the target from carried compasses whose lodestone is gone, as vanilla does. A chunk that is not loaded keeps the target.
- The kernel's first command to a joining player is its last death location. The edge waits for it before the join packet, and repeats it in each respawn packet.
- The location is saved as vanilla's `LastDeathLocation`.

## Consequences

A join packet waits for the kernel's next tick, at most five seconds: the kernel may take a player much later, such as after a failover while a lease runs out, and a client gives up on a silent connection. A client that joined without the location learns it with its next respawn. A new kind of command before this one in the kernel's join ends the connection with a clear error.
