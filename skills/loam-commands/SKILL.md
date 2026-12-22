---
name: loam-commands
description: Use when adding a command to a Loam plugin: manifest syntax, named permissions and operator levels, completions, and handling the command event.
---
Preview: this API changes before 0.7.3.

# Add a command

A command is declared in the manifest and handled as the event `loam:player/command`. The host checks the arguments, builds the client's command tree and completes what is typed, so the plugin writes no parser.

## Steps

1. Declare the command and react to `loam:player/command`.
2. Put a named permission on commands that not everyone may run.
3. In the handler, compare `name()` with your command; every command raises the event.
4. Test with `loam-testing`.

```toml manifest
[[plugin]]
id = "acme:warps"
version = "0.1.0"
kind = "extension"

[plugin.permissions]
request = ["host:clients/read", "host:players/message"]

[plugin.events."loam:player/command"]
react = true

[plugin.named-permissions]
"acme:warp" = 2

[plugin.commands.warp]
description = "Goes to a place"
permission = "acme:warp"
syntax = ["<place:red|blue>"]
```

## The manifest keys

- `commands`: a table for each command with `description`, `permission` and `syntax` (a list; none means the name alone). The name is lower case and not one of the built-in commands. Two plugins with one name stop the load.
- `named-permissions`: `"vendor:name" = level`, 0 to 4, with the plugin's own vendor. The admin changes a level with `[commands.permissions]`.
- Syntax kinds: `word`, `text` (rest of the line, last), `int`, `int(1..5)`, `bool`, `player`, `players`, `position`, `a|b|c`. Words and `<name:kind>` arguments are split by spaces.

## The handler

React with `#[loam::react("loam:player/command")]` on a `&Reaction<PlayerCommand>`. `name()` is the command, `args()` its words, `player` who typed it. `ctx.has_permission(player, "acme:warp")` checks a named permission; `ctx.operator_level(player)` gives the level. To stop any command, subscribe with `decide = { cancel = ["cancel"] }` and return `Decisions::new().cancel()`.

## Limits

The console cannot run a plugin command. Completions are the choices in the syntax and the player names; a plugin cannot compute them.

## Does not cover

Other events: `loam-extension`. Guides: [events](../../docs/guides/sdk/events.md), [commands for admins](../../docs/guides/commands.md).
