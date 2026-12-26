# ADR-0333. The console runs plugin commands

## Context

A plugin's command is an event that otherwise carries a player, and standard input and RCON have none.

## Decision

- Every command of a plugin runs from standard input and RCON unless its declaration says `needs_player`. `Command::sender` is an `Option`.
- The event body `console` carries a number instead of a player, and `host:display/write` `answer-console` answers it.
- The answer is what arrives in the tick of the event. There is no reply handle that lives longer.
- `answer-console` needs `host:display/write`. A call holds what a plugin call may hold, and one command keeps at most 64 KiB of answers. Only a command that runs now keeps an answer, and an RCON client sends one command at a time. An unknown number is logged and ignored. A plugin with that permission can add a line to another plugin's answer. The answer reaches the log, as those of built-in commands do.

## Consequences

A command that answers after a database or HTTP reply answers only the log.
