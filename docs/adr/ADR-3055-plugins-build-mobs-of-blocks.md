# ADR-3055. A plugin claims the head of a pattern to build mobs of blocks

## Context

The core builds golems and the wither when a player or a dispenser sets the head, which no plugin could replace. A claim of `placing` comes after the core has built, and a dispenser builds before it sets a block ([ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md)).

## Decision

- A block claim `build` on the head. The plugin is asked before the core's rule, by a player and by a dispenser, with the state of the head, which a dispenser has not set yet, and with the player.
- The plugin reads the blocks and answers. True: it took the head, and the core builds nothing. False: the core's rule stands, so the other patterns of the head are built as before.
- The player of the call may not be allowed to change every block of a pattern. The plugin asks `can-change` for each block, which answers for the world border and spawn protection. Only the `build` call has an actor, so other calls fail it.
- No switch: a plugin that claims nothing changes nothing ([ADR-0555](ADR-0555-each-part-of-survival-has-a-switch.md) is for parts that leave the core).

## Consequences

- A claim is for a block, not a pattern, so one plugin holds every pattern of a head.
- A plugin that skips `can-change` changes protected blocks, as its other writes can.
- Commands, pistons and plugins that set a head do not ask. The claim `placing` sees those.
- A plugin that is paused or fails leaves the core's rule.
