# ADR-3054. The death event names a mob that exploded

## Context

A mob that explodes is removed before the deaths of its blast are raised, so [ADR-2751](ADR-2751-the-death-event-names-the-mob.md) does not name it. A plugin that gives the head of a mob that a charged creeper killed needs to know which creeper it was.

## Decision

- `orewyn:world/entity-death` names a mob that blew up its victim in `killer-mob`, as that mob was when it exploded. The blow carries it, so it is there also when plugins decide about the damage first.
- The event has `killer-charged`, which is true when that mob was charged.
- What a mob drops because of its killer stays with the plugin.

## Consequences

The record of the event changes, so plugins are built again. The position and the UUID of `killer-mob` may name an entity that is gone, which `host:nbt` cannot read. A killer that bit, hit or shot, and is gone, is still not named.
