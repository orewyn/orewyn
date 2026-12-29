# ADR-2871. Boats break lily pads and take no fall damage

## Context

Issue #2871 asked for boat fall damage and for boats that break lily pads, as vanilla. The bytecode of vanilla 26.4.1 shows that `AbstractBoat.checkFallDamage` only forgets the fall, so vanilla harms neither a boat nor its riders, and that `LilyPadBlock.entityInside` breaks the pad into its drops for any boat.

## Decision

A boat takes no fall damage. The kernel breaks each lily pad that a boat's box reaches into, once a tick, as it does for the other blocks that act on a boat. Plugins do not take part: boats belong to the kernel, and `entity_inside` does not say what is inside.

## Consequences

The kernel looks where the boat is at the end of the tick, not along its path. A pad stops a boat, so the boat still reaches into the pad that it met.
