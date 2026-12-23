# 0280. Commands are declared in the code

Status: accepted

## Context

With [ADR 0206](0206-one-command-registry.md) a plugin wrote each command in `orewyn.toml`, subscribed to `orewyn:player/command`, compared the name in its handler and parsed the words again. Two places could disagree, and nothing checked them. The owner asked for a command framework that makes adding a command easy.

## Decision

- A command is a method with `#[orewyn::command("warp <place:a|b>")]`. The `[commands]` table of the manifest is removed. `[named-permissions]` stays.
- The macro leaves one line of JSON for each method in the `orewyn:commands` custom section. It lands in the core module inside the component, so the reader of packages looks there too. It stays static data: the instance knows every command before any plugin code runs, so name conflicts stop the start, and hot reload and world scope need nothing new. Declaring commands from `init` was rejected for that reason.
- A plugin with a command subscribes to `orewyn:player/command` without saying so.
- The instance matches the line and sends the declaration that matched with a typed value for each argument: players and `~` positions are already resolved. No plugin parses a line.
- A syntax has its own level, so one command can have forms for everyone and forms for operators. The forms of a command are ordered by how specific they are, not by where the code has them.
- What the method returns is the answer to the sender. An error is shown in red.

## Consequences

- One place to add a command, and a parameter of the wrong type does not compile.
- A plugin in another language writes the same section itself.
- A plugin still cannot compute completions, and standard input still cannot run a plugin command.
