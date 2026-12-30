# ADR-3387. Worlds with no storage drop unchanged chunks

## Context

A world with no storage kept every chunk, so its memory grew with the distance that players travelled. A generator is pure in what it reads, but a step that writes its neighbours ([ADR-0739](ADR-0739-writing-steps-run-in-tiles.md)) does not write again into a chunk that is made again beside them.

## Decision

With no storage and no template, a chunk that nobody wants leaves memory and the generator makes it again. It stays when something changed it, when it has entities, when it came with animals, and when the generator has a step that writes its neighbours.

## Consequences

The memory of a world with the vanilla generator still grows with distance ([orewyn/orewyn#3367](https://github.com/orewyn/orewyn/issues/3367)). The inhabited time of a dropped chunk starts again. A plugin sees `chunk-unloaded` and `chunk-generated` again for a chunk that comes back.
