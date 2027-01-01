# ADR-3289. A falling count is held by a ratchet alone

## Context

The check held falling counts in two ways: the ratchets of [ADR-3458](ADR-3458-ratchets-compare-counts-with-main.md), and lists with a count for each file for fixed waits and direct clock reads. Those lists are empty.

## Decision

A count that may only fall is a ratchet. No check keeps a list of old breaches. Fixed waits and direct clock reads have none left, so each breach fails. This replaces [ADR-3110](ADR-3110-a-list-of-fixed-waits-takes-what-main-has.md), and the lists of [ADR-3032](ADR-3032-the-check-refuses-fixed-waits-in-tests.md) and [ADR-3265](ADR-3265-time-comes-from-a-clock-that-tests-control.md).

## Consequences

- What the check accepts does not change.
- A fixed wait or a direct clock read that reaches main has to be removed or, for the clock, allowed with a reason. No list can take it in.
