# ADR-0039. Rank plugins with one global list

## Context

Plugins of one band that set or override one field need a winner that the admin can name.

## Decision

One config list, `events.rank`, orders plugins inside a band for all fields; the first wins. Two plugins of one band with the same kind (Override or Set) on one field, not both ranked, are a conflict, and orewyn refuses to start with a report of every conflict.

`ponytail:` one global list. Upgrade path: a rank list for each event field.

## Consequences

An admin cannot let plugin A win on one field and plugin B on another in the same band, except by moving a band.
