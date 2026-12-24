# i0430. The console runs plugin commands

Status: accepted

## Context

A plugin's command is the event `orewyn:player/command`, which carries a player, so standard input and RCON could not run it. The contracts are not frozen yet.

## Decision

- Every command of a plugin runs from standard input and RCON unless its declaration says `needs_player`. `Command::sender` is an `Option`.
- The event body `console` carries a number instead of a player. `host:display/write` `answer-console` answers it.
- The answer is what arrives in the tick of the event. There is no reply handle that lives longer.
- A region-scope plugin gets the command in one of its regions.

The [six questions](../design/security.md#before-you-merge-a-change) for `answer-console`:

- A call holds what a plugin call may hold; one command keeps at most 64 KiB of answers.
- Only a command that runs now keeps an answer, and an RCON client sends one command at a time.
- The command ends with its event, in the tick that raised it.
- An unknown number is logged and otherwise ignored.
- It needs the grant `host:display/write`. A plugin with that grant can add a line to another plugin's answer, as it can message any player.
- The answer reaches the log, as the answers of built-in commands do.

## Consequences

A plugin that uses its sender has to say so, which is a breaking change of the preview SDK. A command that answers after a database or HTTP reply answers only the log; an answer that waits needs a way to say when it is done.
