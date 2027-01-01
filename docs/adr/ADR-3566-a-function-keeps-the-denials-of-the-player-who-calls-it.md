# ADR-3566. A function keeps the denials of the player who calls it

## Context

[ADR-3528](ADR-3528-plugins-allow-and-deny-permissions-to-players.md) lets a function run up to its own level whatever is denied to its caller. So a player who is denied a command and may use `function` still runs it through any function that holds it, and a macro line can take the command, its target and its values from the arguments that the player types. `function` has one permission for all functions, so an admin cannot allow only the harmless ones.

## Decision

- A function that a player calls keeps that player's denials, operators included. This covers `function` and `execute if function`, typed or run through `execute`, `return run`, a tag or another function.
- A denial also holds for the rights of operators ([ADR-3530](ADR-3530-the-rights-of-operators-are-permissions.md)), such as `orewyn:selector`.
- The level stays that of [ADR-2840](ADR-2840-the-operator-level-of-functions.md). A command about which no plugin says anything runs in a function up to that level, also for a player below it.
- A denied line fails as it does when the player types it. The lines after it run.
- A plugin command in such a function passes the denials on to the lines that its plugin runs for that player ([ADR-0567](ADR-0567-a-plugin-runs-a-command.md)). The level of the function does not count as one that the plugin gives.
- What the instance starts keeps running up to its own level whatever is denied: signs, lecterns, tick and load functions, the rewards of advancements, and every function that these call. So does a line for which a plugin itself asks a higher level than the player has.

## Consequences

- A function can do part of its work for a player who is denied one of its commands. A data pack that must do all of it for everyone starts it from a tick function, a sign or an advancement.
- A denial of `*` with an allowance of `orewyn:command.function` alone lets a player call functions whose commands all fail.
- Allowing `orewyn:command.function` to a player who is no operator still gives the commands in functions that are not denied to them.
- A command that makes the instance start a function, such as one that grants an advancement, is a way round a denial. An admin who denies a command to an operator denies that one too.
