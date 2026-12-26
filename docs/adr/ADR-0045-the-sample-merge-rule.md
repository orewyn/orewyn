# ADR-0045. Merge the server list sample as a set

## Context

Two plugins must both be able to add names to the server list sample.

## Decision

`sample` uses Set operations (Add, Remove), and `online` and `max` accept Modify. A manifest that lists `sample` under `sets` means Add.

## Consequences

A plugin that wants the whole list to be its own cannot replace the others, only remove names it knows.
