# ADR-0497. The kernel keeps a mob's anger

## Context

A neutral mob turns on whoever hurts it and calls its kind, but a mind hears nothing of a hit but that there was one.

## Decision

- Whom a mob is angry at, and for how long, is a field of the entity in the kernel. A hit sets it, on the mob and on the calm ones of its kind near it, and each tick counts it down.
- The mind gets the feet of the target (`MobSenses::target`) and says when it bites (`MobAction::bites`). The kernel makes the bite a `mob_attack` blow through the stages of every other blow.
- A mob says that it fights back, and how hard, by `NativeMobs::bite`.
- Only players anger a mob, as only players are targets of a mind.
- The damage event names no attacker for a bite, as its type names a player.

## Consequences

Anger is lost at a restart. A mob that fights a mob needs a target that is not a player.
