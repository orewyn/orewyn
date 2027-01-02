# ADR-4074. One host call counts for and asks about many players

## Context

Issue #4074: a plugin that counts for every player in every tick makes several host calls for each player. It cannot add the counts up and write them later, because something can read a statistic before the write and no event comes first.

## Decision

`host:progress/write.add-statistics`, `host:clients/read.stances` and `host:players/state.beds` take a list and do for each entry what the call for one player does. They are calls, not components of the players query: they need the permissions of the calls that they stand for, and cost nothing when no plugin asks. The lists are packed bytes, as for the other bulk calls, and hold at most 65536 entries.

## Consequences

A refused change of `add-statistics` does not stop the others, as with one call each. A stale handle fails `stances` and `beds` as a whole. Other calls for one player get a bulk form only when a plugin needs it.
