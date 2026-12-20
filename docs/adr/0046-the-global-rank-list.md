# 0046. The global rank list

Status: accepted

## Context

Plugins of one band that set or override one field need a winner. The admin must be able to name it.

## Decision

One list in the config, `events.rank`, orders plugins inside one band for all fields; the first wins. Two plugins of one band with the same kind (Override or Set) on one field, not all in the list, are a conflict, and the host refuses to start with a report of every conflict. ponytail: one global list. Upgrade path: a rank list for each event field if admins need different winners on different fields.

## Consequences

One line fixes most conflicts. An admin who needs plugin A to win on `motd` and plugin B on `max` in one band cannot say so yet; the band move is the other fix.
