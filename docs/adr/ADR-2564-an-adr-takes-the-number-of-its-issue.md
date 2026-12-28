# ADR-2564. An ADR takes the number of its issue

## Context

Pull requests that are open at the same time each took the next free number, which was the same one ([ADR-0347](ADR-0347-adrs-are-numbered-in-each-repository.md)). The merge queue refuses the second, and builds those behind it again ([ADR-0775](ADR-0775-pull-requests-merge-through-a-merge-queue.md)). GitHub numbers the issues and pull requests of a repository in one sequence, so none of those numbers is given twice.

## Decision

- A new record takes the number of the issue that its pull request closes, padded to four digits. A record without an issue of its own takes the number of the pull request.
- The number has four digits or more.
- On a pull request, `cargo xtask check` refuses any other number for a new record. It reads the pull request from the event that started the run, not from the network.
- A record up to ADR-0825 may have a number that was counted up.
- A record that is renumbered ([ADR-0622](ADR-0622-a-record-with-a-clashing-number-is-renumbered.md)) follows the same rule.

## Consequences

- The numbers have gaps, and their order is that of the issues, not of the merges.
- A wrong number shows on the pull request, not in a local check.
- Two pull requests for one issue can still clash; the second takes its own number.
