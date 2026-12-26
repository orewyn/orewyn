# ADR-0622. A record with a clashing number is renumbered

## Context

Two pull requests that merge at almost the same time can put the same number on main twice: GitHub merges a pull request without a condition on what main holds. A record on main never changes ([ADR-0605](ADR-0605-adrs-are-immutable.md)), and a number must name one record.

## Decision

- A record whose number another record on main also has is renamed to a free number. Only the number in its file name and its heading changes. The record that was merged later is the one to rename.
- `cargo xtask check` allows this change and no other to a record on main.
- `cargo xtask merge` compares the numbers with main directly before the merge, and again with the commit that the merge made. The later of two merges always sees both records, so it fails and names the record to rename.

## Consequences

- A clash can still reach main, but never unseen: the thread that caused it renames its record.
- A link from outside the repository to the renamed file breaks.
