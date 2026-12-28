# ADR-0767. A provider can run axolotls

## Context

An axolotl had no body, so no mind was ticked for it. A provider also could not show one playing dead, or tell a new axolotl from one that already has a colour ([ADR-0726](ADR-0726-the-provider-of-mobs-sets-how-they-look.md): it cannot read back what a mob shows).

## Decision

- An axolotl has a body that moves as a fish in water and walks on land. The instance never drowns it, flops it or lets a current push it.
- `playing_dead` is a look of the appearance table, for providers and NPCs.
- The senses of a provider's mob carry `variant`: the name of the variant that it was given, by a mind, a bucket, its parents or a save. A mob that was never given one has none. No other look is read back.
- A bucket of tropical fish that is fed leaves its water bucket.
- Drying out, the colour of a new axolotl and the rare blue baby are the provider's. A new baby of parents with attributes is one with `parents` and no `attributes`.

## Consequences

- The wire form of `orewyn:mobs/api` grows by `variant`, so a provider built with an older SDK is built again.
- In a world whose mobs do not run axolotls, one now falls, can be hurt and does nothing else.
- Drowned and guardians still have no body.
