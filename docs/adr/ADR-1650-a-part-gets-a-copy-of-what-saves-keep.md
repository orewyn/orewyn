# ADR-1650. A part gets a copy of what saves keep

## Context

[ADR-0588](ADR-0588-split-the-state-by-world.md) splits the state by world. Clocks, game rules, borders and weather timers are kept by the ID of a save, which several worlds can have, so their rows cannot move with one world.

## Decision

A part gets a copy of the rows of the saves of its worlds, and the whole keeps its own. The steps that run for a world only read these rows. When the part comes back, only a row that the part read first, from the save, is added to the whole. A debug build stops when a part changed a row.

Everything else that is keyed by world moves with its world. The levels of the weather and the difficulties are among it.

## Consequences

A step for one world must not write what a save keeps: the change would be lost. One step still does. A game test that stops puts back rules, the time, the weather, the difficulty and the border, from the step of the block entities. [Issue 1648](https://github.com/orewyn/orewyn/issues/1648) moves game tests to the part of the tick that has the whole state, which must be done before the steps run on parts.
