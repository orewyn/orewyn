# ADR-0588. The state is split by world

## Context

The worlds of an instance tick one after the other on one thread, and every step of `State::simulate` is a method of one `State` that holds them all. A type for each world with the steps as its methods would move too much code before anything got faster.

## Decision

`State` is split into parts by world, the steps run unchanged on each part, and the parts are put together again.

- A tick has three parts. First, on the tick thread, what crosses worlds (`tick_portals`). Second, the steps from `push_carts` to `flight`, all of them for one world before the next, on the pool. Third, on the tick thread, `rest`, `spread`, `compasses` and `advancements`, which move players between worlds and change clocks that worlds share.
- A part holds one or more whole worlds, and the result may not depend on how worlds are grouped.
- What the steps produce for others (events, news, notes, operations on the store) is ordered by world, then by when it happened in that world, also with one worker. A plugin that hears events of several worlds in one tick sees this order.
- Whatever numbers things counts for each world. Numbers of asks stay unique: part `i` of `n` takes every `n`th number (`split::Numbers`).
- Read-only state is shared by reference. State of the instance (plugin slots, reload, commands, the event pipeline) stays with the tick thread. A world whose blocks a plugin claims runs its steps on the tick thread, because the plugin is one instance that is lent the world.
- With one world, or while the worlds together are too cheap to share, the steps run on the whole `State`.
- Each table implements `split::Split` with a pattern that names every field and has no `..`, and so does the split of `State` itself, so a new field does not compile until its owner says how it splits. An implementation says why it ignores a field. Debug builds split and rejoin in every tick, with one part of all worlds.
- Rows of a player who is in no world stay where they are. Lists are put together in the order of the joins, which is the order of the worlds.
