# i0473. ADR numbers come from issues

## Context

Two open pull requests that each take the next free number can take the same one.

## Decision

- A new ADR is `docs/adr/iNNNN-title.md`, where NNNN is the number of its issue, padded to four digits. It is cited as "ADR i0473".
- A second ADR of the same issue is `iNNNN.2-title.md`, a third `iNNNN.3-title.md`.
- The `i` keeps these names apart from the four-digit names without it, which keep their names.
- `cargo xtask check` calls a file new when `docs/adr/` did not have it where the branch left `origin/main`, and refuses a new one without the `i`. It needs no network.

## Consequences

The numbers do not show the order of the decisions. The check cannot tell whether the number is the right issue.
