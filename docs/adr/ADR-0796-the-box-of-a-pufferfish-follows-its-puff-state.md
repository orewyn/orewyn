# ADR-0796. The box of a pufferfish follows its puff state

## Context

The provider of a world's mobs sets how far a pufferfish is puffed up, a look that clients also size the fish by. The body of a mob belongs to the instance, and `baby` and `size` are refused as looks ([ADR-0726](ADR-0726-the-provider-of-mobs-sets-how-they-look.md)).

## Decision

- `puff_state` is a look of a `pufferfish`: 0, 1 or 2.
- The instance sizes the box from it: 0.35 blocks wide and high at 0, 1.4 times that at 1 and twice that at 2, as vanilla does.
- A provider chooses when a pufferfish puffs up and what it does then.

## Consequences

- A look changes the body here, and only here.
- A vanilla world's `PuffState` is read when the mob loads.
