# ADR-0615. A record with a clashing number is renumbered

## Context

Two pull requests that merge at almost the same time can put the same number on main twice. A record on main never changes ([ADR-0605](ADR-0605-adrs-are-immutable.md)), and a number must name one record.

## Decision

- A record whose number another record on main also has is renamed to a free number. Only the number in its file name and its heading changes.
- `cargo xtask check` allows this change and no other to a record on main.

## Consequences

A link from outside the repository to the renamed file breaks.
