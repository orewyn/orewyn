# i0500. The console logs what commands changed, apart from the operators' lines

Status: accepted

## Context

The game rule `log_admin_commands` was saved and changed nothing. Vanilla logs the line that operators see, under its own rule.

## Decision

As in vanilla, `success` logs `[Name: ...]` to the console while `log_admin_commands` is on, whatever `send_command_feedback` says. Commands typed at the console are not logged again. `broadcast-rcon-to-ops = false` keeps RCON's commands from the log as from the operators.

## Consequences

The rule is on by default, so the log now names each operator's changes.
