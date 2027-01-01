# ADR-3536. A regular expression registers a family of permissions

## Context

A plugin with one permission for each duration of a ban registers each name, and cannot register them all when they have no end.

## Decision

- `[plugin.named-permission-patterns]` holds expressions, each with the value of a `[named-permissions]` entry. It is a table of its own, so that no name of `[named-permissions]` changes its meaning.
- The registry keeps the expression, one entry for the family, and matches a name when somebody asks. It never expands it, also when it has an end (the owner's choice).
- An expression starts with fixed text in the plugin's vendor namespace that ends in `:` or `.`. A check finds the family by that text, so a check of another permission costs what it did.
- It matches the whole name with the `regex` crate, which does not backtrack, over ASCII. It is at most 256 bytes and 64 KiB compiled, a name at most 256 bytes. It is compiled when the manifest is read.
- No two expressions have overlapping fixed text, in one plugin or two, and no name of one plugin is matched by an expression of another. The start refuses it.
- `[commands.permissions]` takes an expression, for the level of the family, or one of its names.
- `host:permissions/read` lists the expression, and `values` tells what a player has of it, from the entries of the players and the config, never by trying values.

## Consequences

- A name that a plugin lists in `[named-permissions]` and its own expression also matches keeps the level of the name.
- A plugin that wants two levels under one fixed text names the exceptions in `[named-permissions]`.
