# ADR-0665. A handler's error is logged

## Context

An event handler or hook that answers nothing could return a `Result`, and the SDK dropped it, so an error left no trace.

## Decision

Such a method returns `()` or `Result<(), E>` where `E` implements `Display`. The dispatch writes an `Err` to the instance log as a warning that names the method. Any other return type does not compile.

## Consequences

An `Err` is not a trap: it is not counted against the plugin, and what the call did before it stays. A plugin whose method returned another value, which was dropped, has to drop it itself. A method that fails on every tick writes a line on every tick.
