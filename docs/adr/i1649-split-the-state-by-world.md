# i1649. The state is split by world

Status: accepted

This amends [ADR 0073](0073-lanes-and-snapshot-phases.md), which split only the work of plugins into lanes.

## Context

The worlds of an instance tick one after the other on one thread (#1517). Every step of `State::simulate` is a method of one `State` that holds all worlds. Giving each world a type of its own with the steps as its methods would move about 12,900 lines before anything got faster (#1637).

## Decision

`State` is split into parts by world, the steps run unchanged on each part, and the parts are put together again.

- **Three parts of a tick.** First, on the tick thread, what crosses worlds (`tick_portals`). Second, the steps from `push_carts` to `flight`, all of them for one world before the next world, on the pool. Third, on the tick thread, `rest`, `spread`, `compasses` and `advancements`, which move players between worlds and change clocks that worlds share.
- **A part holds one or more whole worlds**, so 500 small worlds make a few parts. The result may not depend on how worlds are grouped.
- **Order.** What the steps produce for others (events, news, notes, operations on the store) is ordered by world, then by when it happened in that world, also with one worker. Before, it was ordered by step, then world. No client sees the difference, because a client is in one world. A plugin that hears events of several worlds in one tick does.
- **Numbers.** Whatever numbers things counts for each world, so that no world waits for another. Numbers of asks stay unique: part `i` of `n` takes every `n`th number (`split::Numbers`).
- **What is not split.** Read-only state is shared by reference. State of the instance (plugin slots, reload, commands, the event pipeline) stays with the tick thread. A world whose blocks a plugin claims runs its steps on the tick thread, because the plugin is one instance that is lent the world.
- **Small ticks do not split.** With one world, or while the worlds together are too cheap to share, the steps run on the whole `State`.
- **The guard.** Each table implements `split::Split` with a pattern that names every field and has no `..`, and so does the split of `State` itself. A new field does not compile until its owner says how it splits. Debug builds split and rejoin in every tick, so every integration test runs through it.

The first step (`kernel/split`) covers the tables keyed by player. Rows of a player who is in no world stay. Rows keyed by another entity stay until the entities split (#1651). Lists are put together in the order of the joins, which is the order of the worlds. The debug round trip makes one part of all worlds, so that a debug build keeps the order of a release build.

## Consequences

The steps stay as the tests cover them. Each table is a change of its own. A field that a step writes and that its `join` drops is lost, so each implementation says why it ignores a field.
