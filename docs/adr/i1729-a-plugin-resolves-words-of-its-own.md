# i1729. A plugin resolves words that it parses itself

Status: accepted; follows [i1543.3](i1543.3-a-plugin-runs-a-command.md)

## Context

The instance resolves the selectors and positions of a declared pattern. A chain such as that of `execute` cannot be one pattern, and each step changes the source that the next words count from.

## Decision

- `host:commands/run` `resolve` takes `kind word` lines and a source, and answers with one message, as `run` answers with a result. The SDK calls it `ctx.resolve`, and `#[orewyn::resolved]` gets `Arg` values, the same as a command gets.
- The words are read by the code that reads the arguments of a command, with the same level checks. The level of the source is capped as that of a line that `run` runs.
- The answer is a second call, because a plugin call cannot read the instance while the instance waits for it. A resolve counts in the same depth and per-tick bounds as a line.

## Consequences

- A chain of `n` steps that each need a selector costs `n` calls, at most 32 deep.
- The kinds are entities, players, positions, block positions and rotations. Others are words that the plugin reads itself or with `orewyn::values`.
- The security questions ([standards](../design/security.md)): behind `host:commands/run`; at most 32 KiB; it tells a plugin the UUID, type and position of the entities that a selector matches, which a command that it may run tells too.
