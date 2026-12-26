# ADR-0626. A plugin's command answers over a share of the tick wait

## Context

Each answer of `host:commands/run` is a call into the plugin with a deadline of its own, and a tick runs up to 65,536 lines ([ADR-0567](ADR-0567-a-plugin-runs-a-command.md)), so slow answers could hold a tick until the watchdog ends the process (CWE-400).

## Decision

A plugin gets at most 64 answers, of `run` and `resolve` together, in a tick. The line or the words are still handled at once; only the answer waits, in order, for the next ticks. While 65,536 answers of a plugin wait, no further line of that plugin runs, as past the other limits.

The share is a count, not a measure of time, so a replay gives the same answers in the same ticks. We do not join the waiting answers into one call: they would share one deadline, and a plugin that is well within its limits for each answer would trap.

## Consequences

An answer can come some ticks after its line. A waiting command of standard input, RCON or a function has ended by then, so `command-result` for a late answer does nothing, and a line that the answer's handler runs has no level that the command or a typing operator gave. A plugin that runs more than 64 tagged lines a tick for ever fills its queue.
