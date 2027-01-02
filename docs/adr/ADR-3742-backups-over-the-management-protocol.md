# ADR-3742. A management client starts and follows backups through the kernel

## Context

A panel must start a backup, see how it ended and list the backups without a plugin. Vanilla's management protocol has no method for backups.

## Decision

- `orewyn:backups` and `orewyn:backups/start` are methods of Orewyn's own ([ADR-3740](ADR-3740-orewyns-own-management-methods.md)). Each is a call of the kernel, and so a recorded input of a tick.
- A start passes the same checks as a command and a plugin: the instance makes backups, something is saved and no backup runs. A refusal says which one failed.
- The kernel sends `orewyn:notification/backups/started` and `/ended` for every backup, whoever asked, also the schedule.

## Consequences

The name of a backup is known only when it ends, so `started` has no parameter. The protocol cannot restore or delete a backup: a restore needs a stopped instance.
