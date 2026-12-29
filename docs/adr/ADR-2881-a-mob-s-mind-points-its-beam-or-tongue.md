# ADR-2881. A mob's mind points its beam or tongue by a field of its action

## Context

A client draws the beam of a guardian and the tongue of a frog at the entity that its data names by network ID. A plugin knows players and mobs by UUID, so a [look](ADR-0726-the-provider-of-mobs-sets-how-they-look.md), which holds a value of its own, cannot name one.

## Decision

`MobAction` has a field `aims` of the type `MobTarget`. The instance resolves the UUID and writes the data of the guardian or frog. It is apart from `target`, which decides whom a mob attacks. The value is not saved with the mob, as the network ID holds only for one run.

## Consequences

The beam and the tongue only show; damage and eating are the plugin's. A mob whose mind does not run, as after a restart, points at nobody. Another pointer of vanilla, such as the heads of the Wither, needs a field and a value of its own.
