# Architecture decision records

An ADR records one decision.

## Rules

- A record on main is immutable. Never edit, rename or delete it, not even to mark it as replaced or to fix a link. `cargo xtask check` refuses it. The one exception: when two records on main have the same number, the one merged later is renamed to a free number and nothing else in it changes ([ADR-0619](ADR-0619-a-record-with-a-clashing-number-is-renumbered.md)).
- To change a decision, write a new ADR that states the new decision. Where two records differ, the one that was merged later holds.
- State the decision, not its story: no history, dates, measurements, plans or lists of changed files.
- Context is what forces the decision. Decision is what we do. Consequences are the limits and trade-offs that a reader must know; leave the section out if there are none.
- Link only to other ADRs. Other documents move, and a record cannot follow them.
- A record has no status. A proposal is discussed in its pull request.

## Names

A record is `ADR-NNNN-title.md` and is cited as "ADR-NNNN". A new one takes the next free number. Start from [the template](.TEMPLATE.md).

Records belong to one repository. Never refer to a record of another repository; if this one needs the same decision, write it here too.
