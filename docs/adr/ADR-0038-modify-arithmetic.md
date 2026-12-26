# ADR-0038. Define the arithmetic of modifiers

## Context

Modifiers from many plugins combine into one number, and two runs of one config must not differ.

## Decision

The result of a numeric Value field is `clamp((base + sum of adds) * product of multipliers)`, with adds and multipliers in sort order. The host computes it in `f64`, rounds toward zero with `libm::trunc` and saturates to the range of the field. NaN gives 0, cut to the range. Clamps combine as the intersection of their ranges; an empty intersection takes the clamp of the first decision in sort order, and the inspector says so. An Override ignores all modifiers.

## Consequences

The result is the same on every platform. A field with more than 53 significant bits would lose digits.
