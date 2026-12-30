# ADR-3186. Calls for plugins that take /title, /recipe, /dialog, /test and /function

## Context

A plugin may take a vanilla name ([ADR-0566](ADR-0566-a-plugin-takes-a-vanilla-name.md)). Some built-in commands do things that no call did ([#3186](https://github.com/orewyn/orewyn/issues/3186)). A change applies after the handler, so a command cannot read the result of its own change.

## Decision

- Each part of a title has a call. `clear_title` keeps its meaning, which is `/title reset`; `hide_title` is `/title clear`.
- A plugin asks how many recipes a give or a take would change. The instance keeps the unlocked recipes of each player where plugin reads see them.
- `host:tests/run` answers at once why a run would not start, and whether a test environment function runs the command. The instance holds that as a flag, because it calls the plugin while the function runs.
- `host:commands/run` runs a function as the built-in command does, and ends the function that runs the plugin's command, with a value or with the result of a line. A command that waits for a result gets what the function returns.
- A structure search that takes a tag is a call of its own, `find`, as `/locate` has no radius. It answers as the biome search does, which says the ID.

## Consequences

- A command that runs in a function still learns how a run ended only in a later tick.
- The count of recipes is of the moment of the call: a change that the same handler asked for before is not in it.
