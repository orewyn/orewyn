# ADR-0640. The plugin commands that lines run have a share of a tick

## Context

A line of `host:commands/run` that runs a plugin command calls that plugin at once, with a deadline of its own ([ADR-0565](ADR-0565-plugin-commands-run-where-they-stand.md)). [ADR-0638](ADR-0638-command-answers-over-a-share-wait.md) bounds the answers of a tick but not these calls, and a line that wants no answer gets none, so up to 65,536 slow calls could run in one tick (CWE-400).

## Decision

The lines of a plugin run at most 64 plugin commands in a tick, counted for the plugin that asked for the line, however the line reaches the command. One over that does not run: its result is 0, the sender is told the first time and a warning names the plugin. The count is apart from that of the answers. It is a count, not a time, so a replay runs the same commands.

The command cannot wait for the next tick as an answer does: it runs where it stands, and the rest of an `execute` or a function needs its result. We do not count the calls with the answers in one share: the answers that waited are given at the start of a tick, and would leave a plugin that is behind no command at all.

## Consequences

A line such as `execute as @a run <plugin command>` reaches 64 players in a tick. A plugin that needs more spreads its lines over ticks or calls a contract. Commands that players, operators and data packs run themselves have no share.
