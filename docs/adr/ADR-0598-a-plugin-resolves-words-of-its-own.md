# ADR-0598. A plugin resolves words that it parses itself

## Context

A chain such as that of `execute` cannot be one declared pattern, and each step changes the source that the next words count from.

## Decision

- `host:commands/run` `resolve` takes `kind word` lines and a source, and answers with one message. The SDK calls it `ctx.resolve`, and `#[orewyn::resolved]` gets `Arg` values, the same as a command gets.
- The words are read by the code that reads the arguments of a command, with the same level checks. The level of the source is capped as that of a line that `run` runs ([ADR-0567](ADR-0567-a-plugin-runs-a-command.md)).
- The answer is a second call, because a plugin call cannot read the instance while the instance waits for it. A resolve counts in the same depth and per-tick bounds as a line.
- It is behind the permission of `host:commands/run` and takes at most 32 KiB.

## Consequences

- A chain of `n` steps that each need a selector costs `n` calls, at most 32 deep.
- The kinds are entities, players, positions, block positions and rotations. The plugin reads other words itself or with `orewyn::values`.
- A plugin learns the UUID, type and position of the entities that a selector matches.
