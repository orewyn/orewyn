# ADR-0025. A plugin key is a toggle or a table

## Context

A TOML key cannot be both a boolean and a table.

## Decision

A plugin ID under `[plugins]` has one of two values:

- a boolean: `"example:status" = true`
- a table: `[plugins."example:status"]` with an optional `enabled` (without it the plugin follows its parent) and `permissions.approved = ["host:players/read"]`

A parent toggle disables its children, and a child setting overrides it. The write grant for a component that another plugin defines is an approved permission named `host:components/write:<component>`. `plugin-limits.hard-deadline-ms` must be under 25.
