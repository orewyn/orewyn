# 0710. The kernel ticks and enforces the world border

Status: accepted

## Context

[ADR 0185](0185-the-world-rules-crate.md) put the border's state and geometry in `orewyn::vanilla::rules`, and nothing ran it. The kernel moves players and changes blocks, and it must not depend on `orewyn-vanilla`.

## Decision

- The border is `orewyn_shared::world::border`, beside the game rules ([ADR 0663](0663-the-kernel-holds-the-game-rules.md)); `orewyn::vanilla::rules` re-exports it.
- The kernel reads the border of a world the first time it needs it, through `orewyn::model::rules::SavedBorder`, and ticks it while it moves. A change is saved at once; a moving border is saved at vanilla's autosave interval and at shutdown. Worlds of one dimension of a save share it.
- The edge is told the whole border with `initialize_border` when a player enters a world and after each change, instead of one packet for each field.
- A move from inside to outside the border is refused and the player set back. A player who is already outside moves freely, and a spectator passes, as in vanilla. A block outside cannot be broken, placed, used or poured into. Commands and plugins are not limited.
- The way through a Nether portal is clamped into the destination's border.

## Consequences

A world with no physics provider keeps its border too. A replay does not record borders and starts from the default one. Harm outside the border is applied by the environment step ([#351](https://github.com/orewyn/orewyn/issues/351), [ADR i0197](i0197-environment-damage-reads-the-blocks-around-a-player.md)).
