# ADR-3425. An admin can turn off any command

## Context

`commands.disabled` ([ADR-0157](ADR-0157-one-command-registry.md)) reached only the built-in commands, and plugins now provide most of them.

## Decision

- `commands.disabled` turns off every command of a name, built in or from a plugin. Such a command is never registered: it is left out of the one table that the tree, completion, `help` and every way to run a line read.
- A plugin's `alias` records the name that it stands for, so it goes with that name. An alias that is turned off goes alone.
- What the instance itself leaves out (the built-in commands of `vanilla:commands`, `instance` outside a game instance, `setidletimeout` on one) is kept apart from the key, so a plugin may still provide it.
- A proxy applies the key to its own commands.

## Consequences

An admin can turn off `stop` or `op`; the process still stops on a signal and the ops file can still be edited. Two plugins that declare one name still stop the start, also when the name is off. A plugin built with an older SDK records no alias, so its aliases stay until it is built again.
