# i1284. A monster's target is its anger

Status: accepted

## Context

A monster goes for a player on sight, keeps them while it sees them and calls its kind when hurt. The kernel already keeps whom a mob is angry at ([ADR i1250](i1250-the-kernel-keeps-a-mob-s-anger.md)), and a mind sees neither the line of sight nor who may be attacked.

## Decision

- The kernel picks the target, with the sight of the sensors, and keeps it as the mob's anger. A monster's anger lasts 3 seconds past the last look that found the player.
- What sets a monster apart from an animal is `NativeMobs::monster`: follow range, armour, experience, whether it is undead and whether it burns in the sun. The kernel names no monster for these.
- A door is broken by the mind, which counts the ticks and says which door (`MobAction::door`). The kernel shows the cracks and takes the door away.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change): no new input, listener, queue, config key or host import. Each monster looks twice a second, at the cost of the players of its world and one ray for each in range.
