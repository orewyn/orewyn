# ADR-2548. A claimed piston asks before it moves

## Context

A plugin that protects blocks watches `orewyn:block/piston`, which names the farthest block that a move reaches. A claimed piston moves by the rules of its plugin ([ADR-0785](ADR-0785-plugins-move-blocks-over-ticks.md)), so Orewyn cannot work out that reach, and it cannot call listeners while a claim call runs.

## Decision

- A claim of a block asks with `can-move` of `host:blocks/level`: the piston, its block event and the farthest block that the move fills or takes a block from.
- While a plugin watches the event, the first ask raises it and answers no. A move that nothing cancels raises the block event again, and the same ask then answers yes.
- An answer of yes is good for the one run of that block event. An ask with another reach raises the event again.
- Only a block whose block event a plugin claims can ask.

## Consequences

- Orewyn does not enforce the ask: a claim that moves blocks without it raises no event, as its other writes raise none.
- As for a piston of the core, a watched move starts one tick later.
