# ADR-0818. Plugins seat riders on boats and minecarts

## Context

`host:entities/any.mount` of [ADR-0768](ADR-0768-plugins-mount-and-dismount-entities.md) reaches players and entities only. Boats and minecarts are no entities: the core runs them and keeps them with their chunks. Who rides a minecart and what a passenger does to it is fallow's ([fallow#299](https://github.com/orewyn/fallow/issues/299)).

## Decision

- The vehicle of `mount` can also be a boat or a minecart, named by the UUID that `placed` and the mount events use. No host import is new.
- Any boat or minecart takes any number of players and entities, also one with a chest, as in ADR-0768. A player steers a boat ahead of an entity that was there first. Nobody steers a minecart.
- The core carries the riders and draws nothing more from them: a rider changes no drag, gives a cart no push and gets off no activator rail. A rider pushes no cart.
- The seat is not saved, as for a boat so far.

## Consequences

- A boat or a minecart can not ride anything, and can not be moved onto a player or an entity.
- A boat or minecart that a tick has not tracked yet takes no rider.
- What vanilla does to a ridden minecart needs more from the core. A plugin that provides it asks for that.
