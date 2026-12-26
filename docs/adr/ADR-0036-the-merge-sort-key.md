# ADR-0036. Sort decisions by a fixed key before merging

## Context

The result of an event must not depend on the order in which plugins were called.

## Decision

The host sorts the decisions of one field by (kind precedence, band, admin rank, plugin ID), stably, before it merges them.

- Kind precedence: Allow 1, Cancel 2, Override 3, Set 4, Modify 5.
- Bands: admin, protection, gameplay, cosmetic.
- A plugin that is not in `events.rank` ranks after all that are.
- Sums and products run in this order. Two decisions of one kind with one value agree and do not conflict.
- An Allow removes only the Cancels of lower bands, so an admin Cancel stands against an admin Allow.
- Pipeline fields with no rank run in plugin-ID order and give a warning in the conflict report, not an error.

## Consequences

A merge is a pure function of a set of decisions, and every tie has a defined winner.
