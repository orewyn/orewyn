# ADR-0565. A plugin's command runs where `execute` or a function puts it

## Context

To provide vanilla's commands, a plugin's command has to run wherever vanilla runs a command, with the executor, place and world that `execute` or a function give it.

## Decision

- Each command call carries its source: the sender, the executor (an entity, a player or nothing), the world, the position, the rotation, the operator level and who hears the answer. `cmd.player()` is the executor, as `@s` is.
- When `execute`, `return run` or a function runs a plugin's command, the instance calls the plugin at once, applies what it asked for and only then goes on.
- The command has a result: 1, 0 when it returns an error, or what `host:display/write` `command-result` gave. `return run` reads it.
- A line that a player, a sign, standard input or RCON runs directly is the event `orewyn:player/command`, which other plugins see and cancel. A command inside `execute` or a function raises no event of its own.
- A plugin's pattern takes every kind of argument that vanilla's commands do, with the client's parser for it. The instance resolves what needs the source (positions, rotations, selectors, a message); the rest reaches the plugin as checked text. Vanilla's types that are only a list of words are choices.

## Consequences

- A plugin's command costs a call of the plugin for each source that runs it, bounded by `max_command_forks`, `max_command_sequence_length` and the call deadline.
- What the plugin raises runs in the next tick.
