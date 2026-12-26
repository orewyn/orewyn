# 0043. The sort key for merges

Status: accepted

## Context

The result of an event must not depend on the order in which plugins were called, because the parallel regions milestone calls them in parallel. Float multiplication is not associative, so the order of the multipliers matters too.

## Decision

The host sorts the decisions of one field by (kind precedence, band, admin rank, plugin ID) before it merges them, and the sort is stable. Kind precedence: Allow 1, Cancel 2, Override 3, Set 4, Modify 5. Bands: admin, protection, gameplay, cosmetic. A plugin that is not in `events.rank` ranks after all that are. Sums and products run in this order. Two decisions of one kind with one value agree and do not conflict. An admin Cancel stands against an admin Allow, because an Allow removes only the Cancels of lower bands. Pipeline fields with no rank run in plugin-ID order and give a warning in the conflict report, not an error.

## Consequences

A merge is a pure function of a set of decisions, which property tests check by permuting them. Admins get a defined winner for every tie.
