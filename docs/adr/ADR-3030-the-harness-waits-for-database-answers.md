# ADR-3030. The harness waits for database answers between ticks

## Context

The database answers a plugin beside the ticks, so on a busy machine the answer to a join came after step 1 had started, and a scenario saw it ([#3030](https://github.com/orewyn/orewyn/issues/3030)). [ADR-0723](ADR-0723-the-harness-runs-in-lockstep.md) holds a test to the same ticks on any machine.

## Decision

An instance whose start is held (`held_start`, which only the harness sets) runs no tick while a database request has no answer in the kernel's queue. The next tick takes the answer in.

Rejected: a test that accepts the message in any step, which leaves every test of a plugin with a database to do the same.

## Consequences

In a test, a database answer reaches its plugin in the tick after the request, however long the query takes. A tick of a test takes as long as its queries. A test cannot show what a plugin does while the database is slow. An instance outside the harness does not wait.
