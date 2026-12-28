# ADR-0756. A command of the console or RCON waits for a later answer

## Context

A command of standard input or RCON ends in the tick of its event ([ADR-0333](ADR-0333-the-console-runs-plugin-commands.md)), but what a plugin reads with `ctx.fetch_data`, a database or HTTP is answered ticks later.

## Decision

The plugin says that the command waits (`host:display/write` `command-wait`, `Command::later` in the SDK) and that it is done (`command-done`, `Later::done`). Until then, or for 100 ticks, the command takes text and a result and keeps the sender's level. This replaces the sentence of ADR-0333 that no reply handle lives longer.

The kernel does not tie the command to the tickets of the calls: an answer can need several of them, a task or a job. The limit is in ticks, so that a replay ends the command at the same point, and 100 ticks are 5 seconds at 20 ticks a second, under the 10 that RCON waits.

## Consequences

A plugin that forgets `done` delays its command by 100 ticks. A command that `execute` or a function runs does not wait, since the next line needs its result. A `Later` is not kept over a reload: the command then ends at its limit. At a tick rate under 10, RCON gives up before the limit.
