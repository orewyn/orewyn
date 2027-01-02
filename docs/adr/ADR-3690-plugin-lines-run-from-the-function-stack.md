# ADR-3690. A plugin's lines in a function run from the function stack, within the sequence limit

## Context

A plugin that takes `/function`, `return` or `/execute` runs lines through `host:commands/run`. Those lines went at most 32 deep ([ADR-0567](ADR-0567-a-plugin-runs-a-command.md)) and ran at most 64 plugin commands in a tick ([ADR-0640](ADR-0640-plugin-commands-of-lines-have-a-share.md)), which data packs exceed with the built-in commands.

## Decision

- Lines that a plugin command asks for while a function or `execute` runs it wait on the runner's stack ([ADR-0515](ADR-0515-functions-run-from-a-stack.md)) and run there, before the next line of the function. They keep the rights of the moment they were asked. Their depth is bounded by `max_command_sequence_length` alone. A `return run` that ran the command gets the value of the first of them.
- The lines of a plugin run as many plugin commands in a tick as `max_command_sequence_length`, at most 1,048,576, in place of 64.
- The answers of such lines are given at once and do not wait for a share ([ADR-0638](ADR-0638-command-answers-over-a-share-wait.md)), because the next line of the function may need what the plugin does with them. A tick runs as many lines as the sequence limit where that is over 65,536.

## Consequences

Each of these calls has a deadline of its own, so a plugin can now hold a tick as long as a data pack can with the built-in commands (CWE-400). The gamerule bounds both, and a plugin is installed by the admin. A command that ran a line in a function has ended before the line runs, so `command_result` for it does nothing. A plugin command that runs another outside a function or `execute` still goes at most 32 deep.
