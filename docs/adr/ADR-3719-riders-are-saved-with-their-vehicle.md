# ADR-3719. The riders of a boat or a minecart are saved with it

## Context

Vanilla keeps a rider in its vehicle, as `Passengers`. [ADR-0521](ADR-0521-boats-among-others.md) saved a mob in a boat as one that rides nothing, and a vehicle of a vanilla world with a rider stayed in the file unseen.

## Decision

- `SavedBoat` and `SavedCart` carry their riders as stored entities. Anvil reads and writes them as `Passengers`.
- A chunk that loads brings the riders into the world and seats them. The kernel writes who sits in a vehicle into its chunk just before a save, as it does for entities.
- A mob in a boat or minecart is saved with the chunk of the vehicle, and leaves memory with it.
- A rider that the kernel does not run is kept by the chunk as an entity of its own, beside the vehicle.

This replaces the saving of ADR-0521. Its other decisions stand.

## Consequences

A rider that the kernel does not run loses its seat, not its data. A structure still places a boat or minecart without riders. Players are not saved as riders ([#3938](https://github.com/orewyn/orewyn/issues/3938)).
