# ADR-0605. An ADR on main never changes

## Context

A record that is edited later, or that tells how a choice came about, cannot be trusted as the statement of what was decided.

## Decision

- A record in `docs/adr/` states one decision, without history. [The rules](README.md) say what it holds.
- A record on main is never edited, renamed or deleted. A new decision is a new record, and where two records differ, the one merged later holds.
- A record links only to other records.
- `cargo xtask check` refuses a change to a record that main has.

## Consequences

A wrong or outdated record stays. A reader finds a later decision through the new record's link to the old one.
