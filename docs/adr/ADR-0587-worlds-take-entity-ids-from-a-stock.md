# ADR-0587. Worlds take entity IDs from a stock

## Context

The steps of different worlds, which run on the workers, spawn, change and remove entities, and the store numbers entities with one counter.

## Decision

- While a step of one world runs, what it does to the store goes into a list of that world. The lists go into the store when the step ends, in the order of the worlds, before any plugin hears of the step. A read in the step sees the list. `portals`, which crosses worlds, and `rest`, `spread`, `compasses` and `advancements` write at once.
- With several worlds, the tick thread fills a stock of entity IDs for each world before the steps: 16, or the most that the world has used in one tick if that is more. What is left stays for the next tick.
- A world that uses its stock up takes every n-th ID past the last one of the store when the step began, where n is the number of worlds plus one, from a place that is its own. No world depends on what another takes.
- With one world there is no stock, and IDs are numbered by the counter.

## Consequences

- With several worlds a new entity can have a lower ID than an older one, and entities are visited in ID order.
- Clients take IDs as `i32`, so there are 2^31. A world that spawns more in one tick than it ever has spends up to n IDs for each spawn past its stock.
