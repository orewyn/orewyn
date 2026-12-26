# ADR-0187. Commands are declared in the code

## Context

Commands written in `orewyn.toml` and parsed again in an event handler are two places that can disagree, and nothing checks them.

## Decision

- A command is a method with `#[orewyn::command("warp <place:a|b>")]`. The manifest has no `[commands]` table; `[named-permissions]` stays.
- The macro leaves one line of JSON for each method in the `orewyn:commands` custom section, in the core module inside the component. It is static data: the instance knows every command before any plugin code runs, so name conflicts stop the start, and hot reload and world scope need nothing new. Declaring commands from `init` would lose this.
- A plugin with a command subscribes to `orewyn:player/command` without saying so.
- The instance matches the line and sends the declaration that matched with a typed value for each argument: players and `~` positions are already resolved. No plugin parses a line.
- A syntax has its own level, so one command can have forms for everyone and forms for operators. The forms are ordered by how specific they are, not by where the code has them.
- What the method returns is the answer to the sender. An error is shown in red.

## Consequences

A parameter of the wrong type does not compile. A plugin in another language writes the same section itself.
