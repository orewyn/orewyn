# ADR-0137. World rules are pure state and decisions

## Context

The kernel, the edge and plugins all need the game rules, the weather, sleeping and the world border, and the rules must be testable without an instance.

## Decision

- `orewyn::vanilla::rules` holds the state and the decisions, with no I/O, threads, packets, host or allocation. Callers pass the facts a decision reads and apply what comes back.
- `orewyn::storage::anvil` saves and loads that state.
