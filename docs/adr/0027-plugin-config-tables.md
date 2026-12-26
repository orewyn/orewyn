# 0027. Plugin config: a toggle or a table for each plugin key

Status: accepted

## Context

The instance plugins prompt shows `"example:status" = true` next to `[plugins."example:status".permissions]`. TOML refuses this: a key cannot be a boolean and a table (the `toml` crate says `cannot extend value of type boolean with a dotted key`).

## Decision

A key of `[plugins]` other than `dir` is a plugin ID. Its value is one of:

- a boolean: `"example:status" = true`
- a table: `[plugins."example:status"]` with `enabled = true` (optional; without it the plugin follows its parent) and `permissions.approved = ["host:players/read"]`

The write grant for a component that another plugin defines is an approved permission named `host:components/write:<component>`. `[plugin-limits]` is as in the prompt, and `hard-deadline-ms` must be under 25.

## Consequences

Both forms work together in one file. A parent toggle still disables its children, and a child setting overrides it. The only change from the prompt is where `enabled` sits when the plugin also has approvals.
