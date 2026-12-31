# ADR-3446. Block hooks run after each command

## Context

The vanilla game runs a block's placement reaction inside the call that sets the block. A plugin's hooks run in a call of their own, so commands of one tick put all their blocks in the world before the first hook reads it, and a circuit can start unlike vanilla's.

## Decision

After each built-in command, the lines of a function included, the hooks that wait for claimed blocks run before the next command.

## Consequences

- A command that changes claimed blocks costs a call of their plugin, so a long function makes many calls where it made one.
- One command that sets many blocks, such as `fill`, sets them all before the first hook, where vanilla runs the hook of each block inside its set.
