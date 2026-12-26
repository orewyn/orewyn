# ADR-0247. The console is a line editor

## Context

The console needs history and completion, and the log prints to the same terminal.

## Decision

- When standard input and output are a terminal that can be drawn on, the binary reads it with `rustyline`. Otherwise it reads lines.
- Completion asks the kernel's command registry with the same function that answers a client's Tab. It offers the built-in commands only, because a plugin command needs a player. The question changes nothing, so a replay does not hold it.
- The log prints above the prompt. A thread of its own hands the lines to the editor, so the kernel waits for the terminal only when 1024 lines are waiting.
- The editor's terminal sends no signal for Ctrl-C, so the console stops the instance itself. `rustyline` is built with `signal-hook`, so it leaves the instance's SIGINT handler alone.
- The binary saves the terminal's modes before the editor starts and restores them at shutdown.
- `deny.toml` excepts `clipboard-win` and `error-code` (Boost Software License), which `rustyline` brings on Windows, rather than allowing the licence for all crates.
- The history is kept in memory only, because lines can name player addresses.

## Consequences

The history is lost at a restart. On Windows the console's modes are not restored after a shutdown that interrupts the prompt.
