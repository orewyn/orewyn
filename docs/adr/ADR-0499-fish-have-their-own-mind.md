# ADR-0499. Fish have a mind and a movement of their own

## Context

The vanilla animals share one mind over `Animal`, a record of food, taming and breeding. A fish has none of those, finds its way in three dimensions and moves by `travelInWater` of `AbstractFish`.

## Decision

- Fish get `FishMind` in the behaviour module, which reuses `Body`, the goal selector, the panic and stroll goals and the path walk.
- `Mover::swims` marks a body that `vanilla:physics` moves as a fish in water.
- The vertical speed that the mind adds is the `flight` of its drive ([ADR-0517](ADR-0517-a-drive-holds-the-flight.md)). `swims` says whether `flight` means a swimmer's or a flier's.
