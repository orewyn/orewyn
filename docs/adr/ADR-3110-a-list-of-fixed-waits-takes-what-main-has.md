# ADR-3110. A list of fixed waits takes what main has

## Context

[ADR-3032](ADR-3032-the-check-refuses-fixed-waits-in-tests.md) refuses a count that is higher than in the lists of main. Pull requests that merge at the same time can leave main with a wait that no list has, and then no list may name it.

## Decision

A count may be as high as the list of main says, or as the number of fixed waits that the code of main has in that file, whichever is higher.

## Consequences

A pull request that adds a fixed wait is still refused, because the code of main does not have it.
