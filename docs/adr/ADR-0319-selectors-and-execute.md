# ADR-0319. A command runs from a source that `execute` can change

## Context

Commands, functions and command blocks need entity selectors and `execute`, which runs a command as and where someone else than its sender.

## Decision

- A command runs from a source: who sent it, and what `execute` changes (what `@s` means, the world, the position, the rotation, the anchor). Built-in commands read the source, never the sender's own place.
- One table in `model::command` gives the steps of `execute`, both to read a line and to build the tree of the client, whose nodes redirect as vanilla's do.
- `run execute` is read as more steps of the same chain, and a line has one budget of 65536 sources, so that no line can overflow the stack or hold the tick for long.
- Vanilla is the reference: `cargo xtask selector-record` records what the vanilla server answers to each case, and a test expects the same from orewyn.

## Consequences

A new built-in command works under `execute` without more code. Steps that need scoreboards or predicates, and the selector options `scores`, `advancements`, `nbt` and `predicate`, are refused.
