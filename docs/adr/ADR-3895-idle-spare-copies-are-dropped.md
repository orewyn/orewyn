# ADR-3895. Idle spare copies of a generator are dropped

## Context

A spare copy of [ADR-0201](ADR-0201-a-generator-copy-for-each-worker.md) was kept for the life of the plugin, with the linear memory that it had grown to, so what an instance kept grew with its threads.

## Decision

A spare that answers nothing for 30 seconds is dropped, all but the one used last. A thread of the host looks for such spares while more than one rests, and ends when at most one is left. This replaces "A spare is made on first need and kept" of ADR-0201.

## Consequences

An instance with idle generation threads keeps one spare for each generator plugin. The first burst after a quiet time starts the others again, which costs their start and what they compute for themselves. The peak while chunks generate is unchanged.
