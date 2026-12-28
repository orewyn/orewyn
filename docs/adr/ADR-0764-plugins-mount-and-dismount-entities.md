# ADR-0764. Plugins seat and take off any player or entity

## Context

A plugin that provides `ride`, or that seats players, has to put one player or entity on another. Riding so far came only from what a player does and from what the provider of mobs does.

## Decision

- `host:entities/any` of [ADR-0642](ADR-0642-plugins-act-on-any-entity.md) has `mount` and `dismount` by UUID, under the same permission, at the end of the tick.
- The rider and the vehicle are each a player or an entity, whoever spawned it. A player can be a vehicle: its own client is told of its riders.
- A vehicle takes any number of riders. A rider gets off what it rides first.
- The instance refuses only what it can not hold: two worlds, a dead or spectating player, a dying mob, and a loop of riders. What vanilla's command refuses beyond that is for the plugin that provides the command.
- An entity on an entity is a passenger of vanilla, and is saved. Every other pair is a seat of [ADR-0500](ADR-0500-boats-and-riding.md), and is not saved.
- A dismount that a plugin asks for raises `orewyn:player/dismount` with the reason `thrown`.

## Consequences

- Minecarts, boats, NPCs, placed entities and falling blocks have no UUID in `any`, so they are no vehicle or rider here.
- The call does not say whether the rider got on.
- A rider of a player keeps the place of the tick before, and the client draws it on the vehicle.
