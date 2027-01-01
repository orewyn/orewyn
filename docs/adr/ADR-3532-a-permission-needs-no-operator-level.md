# ADR-3532. A permission needs no operator level, and plugins list the permissions

## Context

Every named permission had an operator level, so a marker such as a muted or a VIP player also marked the operators. A permission plugin could not learn which names there are.

## Decision

- A `[named-permissions]` entry is a level from 0 to 4, `false`, or a table with an optional `level` and `description`. Without a level, no operator level has the permission.
- `[commands.permissions]` takes the same levels and `false`.
- Standard input and RCON have every permission, also one without a level: nothing allows or denies to them, and whoever has them has the instance.
- `host:permissions/read` lists every permission that `has-permission` answers for: those of plugins, of Orewyn's commands and of the rights of operators, each with its level after the config, its description and its plugin. It needs an approval of its own.

## Consequences

- A command that needs a permission without a level runs for no player until a permission plugin allows it or the config gives it a level.
- A generated command permission takes its description from the command.
