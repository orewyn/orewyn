# i1646. Worlds take entity IDs from a stock

Status: accepted

## Context

The worlds of a tick are to run on the workers ([issue 1517](https://github.com/orewyn/orewyn/issues/1517)). Their steps spawn, change and remove entities, which writes to the store and to the handle table, and the store numbers entities with one counter.

## Decision

- While a step of one world runs, what it does to the store goes into a list of that world. The list goes into the store when the step ends, in the order of the worlds, before any plugin hears of the step. A read in the step sees the list. `portals`, which crosses worlds, and `rest`, `spread`, `compasses` and `advancements` write at once.
- With several worlds, the tick thread fills a stock of entity IDs for each world before the steps: 16, or the most that the world has used in one tick if that is more. What is left stays for the next tick.
- A world that uses its stock up takes every n-th ID past the last one of the store when the step began, where n is the number of worlds plus one, from a place that is its own. No world depends on what another takes.
- With one world there is no stock, and IDs are numbered as before.

## Consequences

- The IDs of several worlds differ from those of one counter, and a new entity can have a lower ID than an older one. Entities are visited in ID order, so that order changes with it.
- Clients take IDs as `i32`, so 2^31 of them. A tick in which nothing spawns spends none, so the rule sets no limit in ticks. A spawn from the stock spends one. A world that spawns more in one tick than it ever has spends up to 501 for each spawn past its stock, with 500 worlds; its stock then holds that many. With 500 worlds that each spawn one entity a second, 2^31 lasts 49 days, as with one counter.
- While the steps are not yet grouped by world, the lists go into the store after each step. When they are ([issue 1652](https://github.com/orewyn/orewyn/issues/1652)), they go in after the last step of the worlds.
