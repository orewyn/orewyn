# ADR-3032. The check refuses fixed waits in tests

## Context

A test that waits for a fixed time before an assertion fails when the machine is too busy to answer in that time. The rule against it was left to reviewers, and tests kept being written with such waits.

## Decision

- `cargo xtask check` reads the tests of every crate with `syn`, in the step "coding standards". It refuses a fixed wait when the next thing after it is an assertion, or when an assertion or an `unwrap` reads what the wait gave. A wait in a loop that ends early is a poll and passes.
- A test that asserts that something does not come, or does not change, calls a helper that says so and makes the assertion itself: `nothing_for` and `stays`.
- The fixed waits that main has are in lists, by file and count. A file must have exactly the count of its list, and no count may be higher than on main. A file that moves takes its count along.
- Each list holds the part of one issue, so that pull requests that shorten different parts do not conflict. The last one removes the lists.

## Consequences

- The check knows the helpers that read for a time by their names, and those of the same file by what they end in. It does not see a fixed wait at the end of a helper that another file defines.
- A fixed wait before another wait passes, because the second one is what the assertion relies on. So does a fixed wait in the time of the game when the test then waits for what it asserts.
