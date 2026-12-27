# ADR-0698. Others see every item use, by the hand that the kernel keeps in use

## Context

[ADR-0685](ADR-0685-held-item-uses-and-cooldowns.md) sets the hand flag of the living entity for goat horns and spyglasses only. Vanilla shows others every use: eating, drinking, drawing a bow, crossbow or trident, blocking and emptying a bundle.

## Decision

The kernel derives the hand in use of each player from the uses that it keeps, once a tick after the steps that start or end one, and tracking sends it as the hand flag. No use sets the flag itself. The dead and spectators use nothing. Plugins read that a player uses an item when it has a hand in use.

## Consequences

A use that ends and starts again within one tick shows as one use.
