# 0690. The console is a line editor

Status: accepted

## Context

The operations milestone needs a console with history and completion. Standard input was read line by line, and the log prints to the same terminal.

## Decision

- When standard input and output are a terminal that can be drawn on, the binary reads it with [rustyline](https://crates.io/crates/rustyline). Otherwise it reads lines as before.
- Completion asks the kernel, which holds the command registry, with the same function that answers a client's Tab. It offers the built-in commands only, because a plugin command needs a player. The question changes nothing, so a replay does not hold it.
- The log prints above the prompt. A thread of its own hands the lines to the editor, so the kernel never waits for the terminal unless 1024 lines are waiting.
- The editor's terminal sends no signal for Ctrl-C, so the console stops the instance itself. rustyline is built with `signal-hook`, so it leaves the SIGINT handler of the instance alone.
- The binary saves the terminal's modes before the editor starts and restores them at shutdown, because the editor may still be reading then.
- On Windows rustyline brings `clipboard-win` and `error-code`, under the Boost Software License, a permissive licence. `deny.toml` excepts those two crates rather than allowing the licence for all.
- The history is kept in memory only: lines can name player addresses.

## Consequences

The console is one more sender of the command registry, not a second parser. The history is lost at a restart. On Windows the console's modes are not restored after a shutdown that interrupts the prompt.
