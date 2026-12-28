# ADR-2560. A mind keeps what its mob holds

## Context

A plugin that runs a world's mobs can put an item from a container into a mob's hand with `host:entities/any`, as a copper golem takes one from a copper chest. That item then dropped with the usual chance of gear, so most of it was lost when the mob died. A mind can take only loose items of the names that its type lists ([ADR-0735](ADR-0735-the-provider-of-mobs-carries-items-and-answers-clicks.md)).

## Decision

- `MobAction::keep` says that the mob keeps what its main hand holds: it drops for certain and the mob no longer despawns.
- The looks of a `copper_golem` have `weather_state` and `state`, under vanilla's names of the values.

## Consequences

- `equip` of `host:entities/any` keeps its meaning for every other use.
- Plugins that provide the contract must be rebuilt.
