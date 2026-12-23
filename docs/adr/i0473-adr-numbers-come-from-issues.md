# i0473. ADR numbers come from issues

Status: accepted

Replaces the ADR numbering rule of [ADR 0126](0126-coding-standards-and-their-guardrails.md).

## Context

Threads took the next free number when they committed. Two open pull requests could take the same one, the check saw it only after one of them had merged, and the other renamed its ADR and every link to it.

## Decision

- A new ADR is `docs/adr/iNNNN-title.md`, where NNNN is the number of its issue, padded to four digits. It is cited as "ADR i0473".
- A second ADR of the same issue is `iNNNN.2-title.md`, a third `iNNNN.3-title.md`.
- The `i` keeps the new names apart from the old four-digit numbers, which already pass the issue numbers.
- Existing ADRs keep their names.
- `cargo xtask check` calls a file new when `docs/adr/` did not have it where the branch left `origin/main`, and refuses a new one in the old form. It needs no network.

## Consequences

- Pull requests of different issues cannot take the same number, so nobody renumbers.
- The numbers no longer show the order of the decisions.
- The check cannot tell whether the number is the right issue.
- A branch that already added an ADR in the old form renames it when it next merges main.
