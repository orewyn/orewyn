# ADR-0347. An ADR is ADR-NNNN and belongs to one repository

## Context

A record must have one short name, and a repository must be readable and buildable without the records of another.

## Decision

- A record is `docs/adr/ADR-NNNN-title.md` and is cited as "ADR-NNNN". A new one takes the next free number.
- A record holds for its own repository only. Nothing refers to a record of another repository. A decision that two repositories need is written in each.
- `cargo xtask check` refuses a badly named record and a number used twice. `cargo xtask merge` refuses a number that main has taken since.

## Consequences

Two open pull requests can take the same number; the one that merges second takes another. Two repositories can hold the same decision and change it apart.
