# ADR-0307. Approve plugin permissions one by one

## Context

A plugin gets only what the admin approved. A plugin copied into the folder must not get all that it asks for.

## Decision

- `plugins.approve-all-permissions` is `false` by default. The key stays, for local test builds.
- A plugin in use that a reload would keep on, because a world needs it, needs its approvals too, also when the new config or package would turn it off; otherwise the reload is refused.
- For each plugin that stays off for this reason, a start, a reload and `--check-plugins` print on standard error the table that approves it. The lines are not a log line: the log escapes quotes and line breaks, and the admin copies them as they are.
- The plugin test harness (`orewyn::test`, `cargo orewyn test`) turns the key on: it runs the author's own plugin, and a permission that the manifest does not ask for is still not linked.

## Consequences

A new plugin does not run until the admin adds its permissions, and the admin must also approve a permission that a new version of a plugin adds.
