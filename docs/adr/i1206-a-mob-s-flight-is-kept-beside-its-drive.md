# i1206. A mob's flight is kept beside its drive

Status: accepted. It adds to [ADR i0206](i0206-living-entities-on-physics.md).

## Context

A flying mob needs a vertical input and no gravity ([issue 1206](https://github.com/orewyn/orewyn/issues/1206)). `Drive` is what steers a living entity, and plugins build it and send it over the host boundary (`drive-mobs`).

## Decision

The vertical input is `flight` of the mind's `MobAction` and of the `Mover`, not a field of `Drive`. `None` means that gravity pulls the body; a number means that it flies, as vanilla's `FlyingMoveControl` sets `yya` and `noGravity`.

Rejected: a field of `Drive`. Plugins write that struct, so it would break them, for a flight that no plugin has asked for.

## Consequences

- A plugin cannot fly a mob. Upgrade path: the field in `Drive` and its byte form.
- A bee with no mind (turned off, or driven by a plugin) falls.

The security questions ([standards](../design/security.md)): a client and a plugin send nothing new. There is no new listener, packet, file, host import, queue or config key, and a flying path counts towards the same node budget as a walking one.
