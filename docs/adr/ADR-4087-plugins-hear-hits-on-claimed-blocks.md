# ADR-4087. Plugins hear hits on claimed blocks

## Context

A left click on a note block plays it, and only the circuit rules of the core heard such a hit. Those rules leave Orewyn for a plugin ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)).

## Decision

- A block has the claim `hit`, with the export `hit-block`. It gets the block and the player.
- It runs once at the start of a dig that the instance accepts, outside creative mode. A dig that the instance refuses, such as one of an unbreakable block, runs no hook.
- It runs in step, so that a hit that breaks the block at once is told before the break. If the plugin takes the block away, the core breaks nothing.
- The core runs no rule of its own for a claimed hit and counts no statistic for it.

## Consequences

- The tick waits for the hook, as for a use of a claimed block.
- A plugin cannot cancel the dig with this hook. It cancels `orewyn:player/dig` for that, and then the hook does not run.
- A hit of bedrock or another unbreakable block is not told.
