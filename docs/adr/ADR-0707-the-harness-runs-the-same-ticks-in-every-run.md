# ADR-0707. The harness runs the same ticks in every run

## Context

Much of what the kernel draws at random, such as the UUID that seeds the mind of a vanilla mob, is seeded with the number of the tick. The harness let the loop run while the instance started and the players logged in, so the tick of the join depended on the machine ([ADR-0105](ADR-0105-the-harness-files-observations-by-tick.md)).

## Decision

- An instance of the harness starts with no tick run.
- Each player queues its login, one after another. Then the loop runs to tick 20 and holds. The players join in tick 21.
- The loop holds before each step that has a console command, until the harness has queued the commands of that step.

## Consequences

Two runs of a scenario draw the same numbers. An action of a player still travels over a socket, so on a loaded machine it can take effect a tick or two late, and what it causes can differ. The plugins of a run get 20 ticks before the join, however long the start takes.
