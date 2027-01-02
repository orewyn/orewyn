# ADR-4094. A block hook puts a chest on a mob

## Context

A plugin that runs a dispenser must put a chest on the mount in front and keep the chest where no mob takes it. The calls of `host:entities/any` apply after the plugin calls of the tick, so they cannot answer.

## Decision

`host:blocks/level` gets `chest-mob`. It asks by block, as a dispenser does, and uses the entities that the call is lent for `spawn-natural`. The core applies its rule for the chest of a dispenser and answers at once. The mob gets the chest when the call is over. The call spends no item.

## Consequences

- A chest is given only from a hook of a claimed block, not by the UUID of a mob.
- Until the call is over, the reads of the call do not show the chest. A second `chest-mob` of the same call passes the mob by.
- Which mobs take a chest stays the rule of the core and of the provider of mobs ([ADR-0754](ADR-0754-the-provider-of-mobs-says-what-a-mount-wears.md)).
