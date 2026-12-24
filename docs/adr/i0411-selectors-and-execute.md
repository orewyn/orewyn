# i0411. Selectors and execute

Status: accepted

## Context

Most commands that are still missing, functions and command blocks need entity selectors and `execute`. The command registry knew a word of syntax per argument, and a command ran as and where its sender was.

## Decision

- A command runs from a source: who sent it, and what `execute` changes (what `@s` means, the world, the position, the rotation, the anchor). Built-in commands read the source, never the sender's own place.
- One table in `model::command` gives the steps of `execute`, both to read a line and to build the tree of the client, whose nodes redirect as vanilla's do.
- `run execute` is read as more steps of the same chain, and a line has one budget of 65536 sources, so that no line can overflow the stack or hold the tick for long.
- Vanilla is the reference: `cargo xtask selector-record` joins players to the vanilla server and records what it answers to each case over RCON, and a test expects the same from orewyn.

## Consequences

A new built-in command works under `execute` without more code. Options and steps that need scoreboards, tags, functions or predicates are refused until orewyn has those. Plugin commands cannot run from `execute` and take no entities; issue 526 covers their arguments.
