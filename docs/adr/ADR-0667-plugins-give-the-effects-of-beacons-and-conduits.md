# ADR-0667. Plugins give the effects of beacons and conduits

## Context

The work of beacons and conduits leaves the core, while the screen, the saved block entity and the client's view stay ([ADR-0563](ADR-0563-plugins-run-station-blocks.md), [#2009](https://github.com/orewyn/orewyn/issues/2009)). Who gets an effect depends on things such as distance and water, which each plugin may rule differently.

## Decision

- A plugin claims the blocks with the hooks `beacon` and `conduit`, with the rules of the other claims. They are functions of `orewyn:block/station`.
- The core keeps the beam, the pyramid, the water and frame, the payment and the choice of powers, the block entity, the sounds and the advancement.
- At each look of vanilla (80 ticks for a beacon, 40 for a conduit) the core tells the plugin the living players who are not spectators within 128 blocks in x and z, with their feet and whether they are wet. The plugin answers with gifts: a player, an effect, its level and its ticks.
- A gift for a player who was not told of is dropped. So the claim lets a plugin give effects only around its blocks, without the permissions of `host:players`.
- A gift lasts at most 10 minutes and never without end, and an instant effect acts once, so what a plugin gives around its blocks does not stay on a player for good.
- A claimed beacon works with `vanilla:crafting` off.

## Consequences

- A beacon or conduit cannot reach further than 128 blocks or give to entities other than players.
- A player can choose only vanilla's powers, since the screen is the client's.
- An effect of a gift is shown as that of a beacon is (ambient).
- A failed call gives nothing until the next look.
