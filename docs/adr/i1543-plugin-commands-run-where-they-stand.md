# i1543. A plugin's command runs where `execute` or a function puts it

Status: accepted; completes [ADR 0280](0280-commands-are-declared-in-code.md)

## Context

A plugin's command could be typed by a player, clicked on a sign or sent by standard input and RCON. `execute` and functions refused it, because it was an event of the line that was typed: it had no executor, place or world of its own, and it ran a tick later or not at all. To provide vanilla's commands, a plugin's command has to run wherever vanilla runs a command.

## Decision

- Each command call carries its source: the sender, the executor (an entity, a player or nothing), the world, the position, the rotation, the operator level and who hears the answer. `cmd.player()` is the executor, as `@s` is, so `execute as` moves the command to another player.
- When `execute`, `return run` or a function runs a plugin's command, the instance calls the plugin's copy of that world (and region) at once, applies what it asked for and only then goes on. The next line sees the change.
- The command has a result: 1, 0 when it returns an error, or what `host:display/write` `command-result` gave. `return run` reads it.
- A line that a player, a sign, standard input or RCON runs directly stays the event `orewyn:player/command`, which other plugins see and cancel. A command inside `execute` or a function raises no event of its own, as built-in commands there do not.

A plugin's pattern takes every kind of argument that vanilla's commands do, with the client's parser for it. The instance resolves what needs the source (positions, rotations, selectors, a message); the rest reaches the plugin as checked text, which keeps the contract small. Vanilla's types that are only a list of words are choices.

## Consequences

- A plugin's command costs a call of the plugin for each source that runs it, bounded by the budgets of `max_command_forks` and `max_command_sequence_length` and by the call deadline.
- What the plugin raises runs in the next tick.
- Plugins must be built again: the call has a new field.
