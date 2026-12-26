# ADR-0157. One command registry, built in and from plugins

## Context

A client wants a command tree and completions, the console runs the same lines, and plugins add commands.

## Decision

- One grammar (`orewyn::model::command`) describes every command: a name, the level it needs and its syntaxes. The same data checks a typed line, builds the client's tree and completes.
- Built-in commands are native code in the kernel, not plugins. An admin turns one off with `commands.disabled`.
- A plugin declares its commands in code ([ADR-0187](ADR-0187-commands-are-declared-in-code.md)) and named permissions in its manifest. A name taken by another plugin stops the load; [ADR-0566](ADR-0566-a-plugin-takes-a-vanilla-name.md) rules on built-in names.
- A level is 0 to 4, as in vanilla. A named permission is a level that the config can change.
