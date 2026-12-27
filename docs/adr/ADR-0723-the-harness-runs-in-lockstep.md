# ADR-0723. The harness runs in lockstep with its script and its chunks

## Context

A test of a plugin must pass on any machine. Chunks made beside the ticks ([ADR-0550](ADR-0550-chunks-are-made-beside-the-ticks.md)) and actions that travel over a socket ([ADR-0711](ADR-0711-the-harness-runs-the-same-ticks-in-every-run.md)) arrive in a later tick on a busy machine, so a wall was not built, a mob never showed and a cast came too late.

## Decision

- An instance whose start is held (`held_start`, which only the harness sets) runs the steps of its chunks inside the tick and waits for them.
- The loop holds before each step that has a console command or an action of a player. The harness queues the commands. Then each player does its actions, one after another, once it has the mark of the tick that the loop holds at, and answers with a pong of the ID of the mark of tick 0, which no tick sends. The edge counts these pongs and raises no event for them. The loop goes on when the count says that every action is queued.
- A call in a plugin test has a hard deadline of 10 seconds.

Rejected: longer waits and more steps in each test, which only move the load at which it fails.

## Consequences

A console command and an action of a player take effect in the same tick in every run, and a chunk is ready in the same tick. A tick of a test takes as long as its chunks, so a test with much new terrain is slower. A player who gets nothing for 3 seconds does its action without the mark, for a full queue drops marks. A plugin that never returns takes 10 seconds to trap in a test.
