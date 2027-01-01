# ADR-3671. A provider says which states answer no update

## Context

A changed block sends 12 neighbour and shape updates, and around most changes most of them reach air. Each searched the chunk map and called the provider, which did nothing ([issue 382](https://github.com/orewyn/orewyn/issues/382)).

## Decision

`BlockBehaviour::is_inert` says that a state answers no neighbour, shape or tick update and has no live hook. It is `false` unless a provider says otherwise, and the vanilla provider says it of air. The kernel asks once for each state and passes the updates of an inert state over, unless a plugin claims the hook. A state that no provider claims is inert.

## Consequences

A provider that calls a state inert and then acts on its updates is never asked. A test holds the vanilla provider to its answer for air. Passed updates still count towards `worlds.max-chained-neighbor-updates`.
