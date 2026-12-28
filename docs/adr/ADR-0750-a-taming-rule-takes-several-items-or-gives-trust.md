# ADR-0750. A taming rule takes several items or gives trust

## Context

The provider of mobs gives the rule of how a mob is tamed ([ADR-0730](ADR-0730-the-provider-of-mobs-gives-the-rules-of-their-bodies.md)). Vanilla tames a cat with cod or salmon, feeds it only once it is tamed, and has an ocelot trust players without an owner.

## Decision

`Taming` names a list of `items`. A wild mob that uses one of them does not breed by it. With `trusts`, the core keeps the trust as an owner of the nil UUID that does not sit, shows it on an ocelot's client, saves it as vanilla's `Trusting` and gives it to no baby. A `Laying` rule with an empty sound drops without one.

## Consequences

- The byte form of `MobRules` changed, so providers must be built again.
- Only an ocelot shows its trust on a client.
- A vanilla world's untamed cat or wolf can no longer be fed into love with the item that tames it.
