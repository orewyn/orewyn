# ADR-0567. A plugin runs a command line and reads its result

## Context

A command that builds on another, such as a plugin's `execute`, runs a command line as another source and reads its result.

## Decision

- `host:commands/run` `run` takes the line and its source (sender, executor, world, place, level, who hears it). The sender may be nothing. It has its own permission, because it gives the plugin the commands of the instance.
- The call queues one operation. The instance runs the line after the plugin returns, before anything else goes on, and sends the result back as a host message to `#[orewyn::command_ran]`, with the tag that the plugin gave. A plugin call cannot call back into itself.
- The level is the lowest of the one asked for and that of the waiting command of standard input, RCON or a function that the line is part of, or 2 when no such command waits.
- A command of a plugin that waits passes the result of its line on with `command-result` ([ADR-0565](ADR-0565-plugin-commands-run-where-they-stand.md)).
- Lines go at most 32 deep, and at most 65,536 run in a tick.

## Consequences

A player's command at level 3 or 4 runs a command of that level through a plugin only as [ADR-0600](ADR-0600-a-plugin-runs-a-line-at-the-sender-s-level.md) says.
