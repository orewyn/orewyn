# ADR-2750. A provider can run drowned

## Context

A drowned had no body, so no mind was ticked for it, and a shot of `orewyn:mobs/api` could not be a trident. [ADR-0767](ADR-0767-a-provider-can-run-axolotls.md) left drowned without a body.

## Decision

- A drowned has a body that walks, on land and on the floor of water. While its drive has a `flight` it swims in water as a fish does, so the mind says which it does, as vanilla's drowned picks between its two move controls.
- The instance never drowns it, shows it in the swimming pose while it swims under water, and pushes it with currents only while it walks.
- A shot can be a `trident`. It flies and hurts as a thrown trident, its kill is the mob's and nobody can pick it up. Any mob that a provider runs can throw one.

## Consequences

- A provider built with an older SDK runs as before: the new projectile is one more value at the end of the list.
- In a world whose mobs do not run drowned, one now falls and sinks, can be hurt and does nothing else.
- Holding the trident, when to throw it, and hunting are the provider's. Guardians still have no body.
