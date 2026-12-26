# ADR-0644. The host kills abandoned MySQL connections

## Context

A MySQL or MariaDB server goes on with a statement after its client stops waiting, and the statement keeps its connection. MySQL's `max_execution_time` ends only a `SELECT`. PostgreSQL has `statement_timeout`.

## Decision

- The host asks for the connection's ID at the start of a batch or a migration. When it gives up, it sends `KILL CONNECTION` for that ID on a new connection.
- A PostgreSQL migration runs under `statement_timeout`, as a batch does.

## Consequences

- Each MySQL batch takes one more round trip.
- The kill needs a free connection on the server. Without one the statement runs on, and the host logs a warning.
- A MySQL migration that is killed stays marked as running, as one that fails does.
- The MySQL and PostgreSQL drivers still receive a whole row before the host sees its size.
