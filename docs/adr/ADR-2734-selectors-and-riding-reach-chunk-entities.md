# ADR-2734. Selectors and riding reach minecarts, boats and placed entities

## Context

Minecarts, boats and placed entities are no entities of the store: each lives with its chunk ([ADR-0262](ADR-0262-placed-entities-live-in-their-chunk.md)). Vanilla's selectors find them, and its `/ride` takes each as the rider and as the vehicle. A plugin that provides such commands needs the same.

## Decision

- A selector finds each minecart, boat and placed entity of a loaded chunk that a tick has tracked. They stay where they are kept; selectors and seats know them by the number that clients know them by.
- `mount` and `dismount` of `host:entities/any` take each as rider and as vehicle, and `riding` reads it. This widens [ADR-0818](ADR-0818-plugins-seat-riders-on-boats-and-minecarts.md). No host import is new.
- A vehicle carries such a rider by moving it, within its world and the loaded chunks. A minecart or boat that rides does not move by itself and is not steered.
- The other acts of `host:entities/any` do not reach them.
- A command of the instance reads their saved `CustomName` and `Tags`, and `tp` moves them within their world. It does not write their tags.

## Consequences

- The seat is not saved. The rider is saved where it was carried to.
- One that no tick has tracked yet is found by no selector and takes no seat.
- A plugin that reads who rides what makes the instance read every minecart, boat and placed entity each tick.
