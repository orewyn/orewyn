# ADR-0798. The mind of a mob fetches, hears, dances and duplicates

## Context

An allay takes an item from a hand and gives it back, looks for more of what it holds, hears note blocks and jukeboxes, dances and makes another allay. A provider of mobs could do none of these ([ADR-0735](ADR-0735-the-provider-of-mobs-carries-items-and-answers-clicks.md)). None of it names an allay.

An allay also had no body, so no mind was ticked for it.

## Decision

- An allay has a body that flies by the vertical input of its drive, takes no fall damage and stays where it is until a mind drives it.
- A click can be answered with `Give`, which puts one of the item into the mob's empty main hand, or `Take`, which gives the player what the mob holds. In `clicks`, `minecraft:air` is an empty main hand and `*` is every item and the empty hand.
- A mind sets `wants` for its own mob, which replaces the `wants` of the type. It is not saved.
- The senses carry `note`, a note block that played within 16 blocks since the last tick with no wool between, and `jukebox`, a jukebox that plays within 10 blocks. A note block is any sound that a block plays in the `records` category, whoever runs the redstone. Neither is a vibration.
- `dancing` is a look of an allay.
- A mind sets `duplicate` to make another mob of its type where it stands. The type needs a `breeding` rule, whose `rest` both mobs take, and a mob that rests or is a baby makes none. The senses carry `resting`.

## Consequences

- The wire form of `orewyn:mobs/api` grows, so a provider built with an older SDK is built again.
- A type with `*` in `clicks` takes every click of a main hand, so a player cannot ride or feed it by hand. Shears on a leash, a name tag, a spawn egg and a lead still act first.
- A world keeps at most 256 note blocks of one tick for its minds.
- Only the minds of a plugin are told of notes and jukeboxes.
