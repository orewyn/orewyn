# ADR-2751. The death event names the mob that killed

## Context

A villager that a zombie kills can turn into a zombie villager. That is gameplay, so a plugin does it (orewyn/fallow#286), but `orewyn:world/entity-death` named a killer only when a player did it.

## Decision

- `orewyn:world/entity-death` carries `killer-mob`, the mob that dealt the last blow when no player did. It bit, hit or shot the victim.
- It is the `entity-info` of the victim's own field, so a plugin gets its type, its owner and its UUID.
- `killer` stays a player.
- Orewyn does not turn the victim. A plugin cancels the death, reads the victim with `host:nbt`, summons the new mob with that data and removes the victim.

## Consequences

The record of the event changes, so plugins are built again. A killer that is gone when the event is raised is not named.
