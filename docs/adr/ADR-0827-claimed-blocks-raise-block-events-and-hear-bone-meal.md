# ADR-0827. Claimed blocks raise block events and hear bone meal

## Context

A plugin that claims a block replaces the rule of the core for it, but its writes raised no block event, so no plugin could cancel them, and only a hand could give it bone meal.

## Decision

A block hook changes blocks with a cause through `level.change`, which makes one change of the core: it raises the `orewyn:block/*` event of the cause and waits a tick while the event is watched. `level.set` stays a plain write. `bone-meal` is a hook that a plugin claims like any other, and every source of bone meal reaches it: a hand, a dispenser and a plugin.

## Consequences

The plugin chooses whether a write is watched. A claimed `bone-meal` hook loses the core's rule, also when it returns false. The off hand gives no bone meal.
