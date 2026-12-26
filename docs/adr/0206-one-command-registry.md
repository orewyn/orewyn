# 0206. One command registry, built in and from plugins

Status: accepted; how a plugin declares a command is superseded by [ADR 0280](0280-commands-are-declared-in-code.md)

## Context

A client wants a command tree and completions, the console runs the same lines, and plugins add commands. The [chat and commands milestone](../milestones/chat-and-commands.md) lists the vanilla commands as first-party plugins `vanilla:commands/...`.

## Decision

- One grammar (`orewyn::model::command`) describes every command: a name, the level it needs and its syntaxes. The same data checks a typed line, builds the client's tree and completes.
- Built-in commands are native code in the kernel, not plugins. They act on the store, the access lists and the tick loop, for which there are no host contracts. An admin turns one off with `commands.disabled`.
- A plugin declares commands and named permissions in its manifest. A command runs as the event `orewyn:player/command`, which the plugin reacts to. A name taken by a built-in or another plugin stops the load.
- A level is 0 to 4, as in vanilla. A named permission is a level that the config can change.

## Consequences

- The vanilla commands are not first-party plugins, which the milestone asks for. Moving them needs host contracts for the access lists and teleports across worlds.
- The console cannot run a plugin command, because the event has a player.
- A plugin cannot compute its completions; static words and player names are completed.
