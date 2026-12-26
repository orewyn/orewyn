# ADR-0224. The recorder refuses the world of a failed server

## Context

A vanilla server that runs out of memory while it records leaves an incomplete world, which would become a reference.

## Decision

Stopping a reference server fails if it did not exit cleanly or its log holds `java.lang.OutOfMemoryError`. The recorder gives each server 8 GB of heap through `JDK_JAVA_OPTIONS`, unless that variable is already set.

## Consequences

A short machine gets a failed recording in place of a wrong one.
