# i1250. The kernel keeps a mob's anger

Status: accepted

## Context

A neutral mob turns on whoever hurts it and calls its kind, as `NeutralMob` and `HurtByTargetGoal` do. A mind sees only its own senses and hears nothing of a hit but that there was one.

## Decision

- Whom a mob is angry at, and for how long, is a field of the entity in the kernel. A hit sets it, on the mob and on the calm ones of its kind near it, and each tick counts it down.
- The mind gets the feet of the target (`MobSenses::target`) and says when it bites (`MobAction::bites`). The kernel makes the bite a `mob_attack` blow through the stages of every other blow.
- A mob says that it fights back, and how hard, by `NativeMobs::bite`.
- Only players anger a mob, as only players are targets of a mind.
- The damage event names no attacker for a bite, as its type names a player.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change): no new input, listener, queue, config key or host import. A player can make each wolf near by angry with one hit, at the cost of one pass over the entities for each hit that counts.

## Consequences

- Another neutral mob needs only its numbers.
- Anger is lost at a restart. Upgrade path: vanilla's `anger_end_time` and `angry_at`.
- A mob that fights a mob needs a target that is not a player.
