# ADR-3042. The shared window helpers may assert after a fixed wait

## Context

The check of [ADR-3032](ADR-3032-the-check-refuses-fixed-waits-in-tests.md) tells tests to use `nothing_for` and `stays`, and it also finds the fixed wait inside them, today in `none_in` and `stays`. That kept two files in its lists for good.

## Decision

The check does not refuse the fixed waits of the functions named `none_in` and `stays` in `crates/orewyn/tests/it/common`. No other function and no other folder is exempt.

## Consequences

A new helper that needs a window must be one of these, or the check and a new record must name it. The check trusts that both assert what they say.
