# Architecture decision records

An ADR records one decision.

## Rules

- A record on main is immutable. Never edit, rename or delete it, not even to mark it as replaced or to fix a link. `cargo xtask check` refuses it. The one exception: when two records on main have the same number, the one merged later is renamed to a number that the rule for new records gives it, and nothing else in it changes ([ADR-0622](ADR-0622-a-record-with-a-clashing-number-is-renumbered.md)).
- To change a decision, write a new ADR that states the new decision. Where two records differ, the one that was merged later holds.
- State the decision, not its story: no history, dates, measurements, plans or lists of changed files.
- Context is what forces the decision. Decision is what we do. Consequences are the limits and trade-offs that a reader must know; leave the section out if there are none.
- Link only to other ADRs. Other documents move, and a record cannot follow them.
- A record has no status. A proposal is discussed in its pull request.

## Names

A record is `ADR-NNNN-title.md` and is cited as "ADR-NNNN". Start from [the template](.TEMPLATE.md).

A new record takes the number of the issue that its pull request closes, padded to four digits: the pull request that says "Closes #2564" adds `ADR-2564-title.md`. A record without an issue of its own, such as the second one of a pull request, takes the number of the pull request. GitHub numbers both in one sequence, so no two open pull requests take the same number. Never take the next free number. `Lint` refuses any other number on a pull request ([ADR-2564](ADR-2564-an-adr-takes-the-number-of-its-issue.md)). It reads the description as it was at the last push, so write "Closes #n" when you open the pull request.

Records up to ADR-0825 were counted up instead. An open pull request that holds a number up to there keeps it.

Records belong to one repository. Never refer to a record of another repository; if this one needs the same decision, write it here too.
