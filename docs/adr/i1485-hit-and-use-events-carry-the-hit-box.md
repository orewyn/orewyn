# i1485. The attack and interact events carry the target's hit box

Status: accepted

## Context

A reach check needs the size of what was hit. The sizes are inside the kernel, so the anti-cheat could judge hits on players only.

## Decision

- `target-entity` carries `width` and `height`, so every event that names an entity has them, not only `attack` and `interact-entity`.
- The box is the one the instance itself uses: a baby is half as large, an interaction entity has its own two values, and a hanging entity has the box of its facing, so `width` is its wider side on the ground.
- An entity with no hit box, such as a marker armour stand, has 0 for both.
- A player target stays a handle: its box follows its pose, which the plugin reads from the player.

## Consequences

`TargetEntity` has two more fields, so plugins are rebuilt. A slime or magma cube has the size of the smallest one, as the kernel's own table does.
