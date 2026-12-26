# i1748. A plugin reports what its command changed

Status: accepted; follows [i1543](i1543-plugin-commands-run-where-they-stand.md)

## Context

A built-in command that changes something is heard by the other operators and written to the log, as `send_command_feedback` and `log_admin_commands` say. A plugin's command could only answer its sender.

## Decision

- `host:display/write` `command-success` takes the text and the source of the call: sender, executor, world, who hears it and the console number. The SDK calls it `cmd.succeed`, which a command uses instead of returning its message.
- The instance does what it does for its own commands: the sender hears the text with its styles unless `send_command_feedback` is off, standard input and RCON always hear it, the other operators get the plain text as a grey line, and the log gets it. The keys `broadcast-console-to-ops` and `broadcast-rcon-to-ops` apply.
- It is a call of its own, not part of the return value: a command that only answers a question must not tell the operators.
- The source is what the plugin passes back, as for `host:commands/run`. The instance keeps no state for each call.

## Consequences

- A plugin with `host:display/write` can write a line that names any player or entity whose UUID it knows. The log line carries `plugin.id`, so it is traceable.
- The security questions ([standards](../design/security.md)): no packet, key, queue beyond the ops of the tick, or listener. The text is at most 32 KiB, control characters become spaces, so one call writes one line.
