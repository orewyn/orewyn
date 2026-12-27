# ADR-0679. Plugins tell advancements of an eye of ender

## Context

Eyes of ender are thrown by a plugin ([fallow#239](https://github.com/orewyn/fallow/issues/239)), so the kernel does not know of the deed that `minecraft:used_ender_eye` waits for ([ADR-0285](ADR-0285-the-kernel-reports-deeds.md)).

## Decision

- `host:progress/write` ([ADR-0379](ADR-0379-plugins-change-progress.md)) gets `used-ender-eye`, which takes the player and the column that the eye flies towards. The kernel reports it as a deed of its own.
- The host measures the distance on the ground from the player to the column, as vanilla does. The plugin does not state a distance.
- The `distance` condition of the trigger is a number or `min` and `max`, as vanilla 26.4.1 reads it, not a distance by axes.
- There is one function for this trigger and no general one that takes a trigger and its facts.

## Consequences

Another trigger whose deed only a plugin knows needs a function of its own. An advancement that a plugin grants by name is unchanged.
