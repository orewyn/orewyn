# ADR-0508. A monster's target is its anger

## Context

A monster goes for a player on sight, keeps them while it sees them and calls its kind when hurt, and a mind sees neither the line of sight nor who may be attacked.

## Decision

- The kernel picks the target, with the sight of the sensors, and keeps it as the mob's anger ([ADR-0497](ADR-0497-the-kernel-keeps-a-mob-s-anger.md)). A monster's anger lasts 3 seconds past the last look that found the player. A monster looks twice a second.
- What sets a monster apart from an animal is `NativeMobs::monster`: follow range, armour, experience, whether it is undead and whether it burns in the sun. The kernel names no monster for these.
- The mind breaks a door: it counts the ticks and says which door (`MobAction::door`). The kernel shows the cracks and takes the door away.
