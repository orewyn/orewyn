# ADR-0599. A plugin reports what its command changed

## Context

What a command changes is heard by the other operators and written to the log, as `send_command_feedback` and `log_admin_commands` say. A command that only answers a question must not tell the operators.

## Decision

- `host:display/write` `command-success` takes the text and the source of the call: sender, executor, world, who hears it and the console number. The SDK calls it `cmd.succeed`, which a command uses instead of returning its message.
- The instance does what it does for its own commands: the sender hears the text with its styles unless `send_command_feedback` is off, standard input and RCON always hear it, the other operators get the plain text as a grey line, and the log gets it. `broadcast-console-to-ops` and `broadcast-rcon-to-ops` apply.
- The source is what the plugin passes back, as for `host:commands/run`. The instance keeps no state for each call.
- The text is at most 32 KiB and control characters become spaces, so one call writes one line.

## Consequences

A plugin with `host:display/write` can write a line that names any player or entity whose UUID it knows. The log line carries `plugin.id`.
