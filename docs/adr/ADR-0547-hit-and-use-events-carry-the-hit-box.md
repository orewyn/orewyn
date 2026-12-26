# ADR-0547. Events that name an entity carry its hit box

## Context

A reach check needs the size of what was hit, and the sizes are inside the kernel.

## Decision

- `target-entity` carries `width` and `height`, so every event that names an entity has them.
- The box is the one the instance uses: a baby is half as large, an interaction entity has its own two values, and a hanging entity has the box of its facing, so `width` is its wider side on the ground.
- An entity with no hit box, such as a marker armour stand, has 0 for both.
- A player target stays a handle: its box follows its pose, which the plugin reads from the player.

## Consequences

A slime or magma cube has the size of the smallest one.
