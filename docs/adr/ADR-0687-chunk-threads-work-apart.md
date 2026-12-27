# ADR-0687. Chunk threads work apart from each other

## Context

Copies of a generator plugin that make chunks beside each other need the same terrain and decorations, so one computes them and the others wait. In a pre-generation on 4 cores, the chunk threads spent about a third of their time in that wait. The 64 chunks of a run that were asked for at once were 4 columns of 16, too small an area to keep the threads apart.

## Decision

A chunk thread takes the handed out step that is farthest from being within 8 chunks of where another thread works, then the one closest to its own last step, then the oldest. This replaces the fixed tiles that each thread preferred. A pre-generation run asks for 256 chunks at once.

## Consequences

A run holds more chunks in memory, about 30 MiB more on 4 cores. The order in which steps run depends on the timing of the threads, as before; a step is a pure function of what it reads, so the chunks do not change. Steps that players wait for are still handed out nearest first, and a thread may take them in another order within what is handed out.
