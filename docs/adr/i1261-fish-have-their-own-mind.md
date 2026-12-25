# i1261. Fish have a mind and a movement of their own

Status: accepted

## Context

The vanilla animals share one mind over `Animal`, a record of food, taming and breeding. A fish
has none of those, finds its way in three dimensions and moves in water by `travelInWater` of
`AbstractFish`, not by that of other living entities.

## Decision

Fish get `FishMind` in the behaviour module, which reuses what the goals see (`Body`), the goal
selector, the panic and stroll goals and the path walk. `Mover::swims` marks a body that
`vanilla:physics` moves as a fish in water. The vertical speed that the mind adds travels in the
field that a flier uses, `flight`.

## Consequences

The other water creatures can follow with their own mind or this one. `flight` means one thing
for a flier and another for a swimmer, and `swims` says which.
