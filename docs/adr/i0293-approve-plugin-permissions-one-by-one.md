# i0293. Approve plugin permissions one by one

Status: accepted

## Context

[ADR 0063](0063-approve-all-permissions-by-default.md) approved every permission that a plugin asks for, to keep local testing easy. A plugin copied into the folder then got all that it asked for, and the admin saw one warning. The [threat model](../design/security.md#threat-model) says that a plugin gets only what the admin approved.

## Decision

- `plugins.approve-all-permissions` is `false` by default. The key stays, for local test builds.
- A plugin in use that a reload would keep on, because a world needs it, needs its approvals too, also when the new config or package would turn it off; otherwise the reload is refused.
- For each plugin that stays off for this reason, a start, a reload and `--check-plugins` print on standard error the table that approves it. The lines are not a log line: the log escapes quotes and line breaks, and the admin copies them as they are.
- The plugin test harness (`orewyn::test`, `cargo orewyn test`) turns the key on: it runs the author's own plugin, and a permission that the manifest does not ask for is still not linked.
- `ponytail:` the printed table is text, not an edit of the file; upgrade to an `orewyn approve <plugin>` command if admins ask for one.

## Consequences

A new plugin does not run until the admin reads and adds its permissions. An instance whose config relied on the old default stops loading its plugins until then, or until it sets the key to `true`; the change is breaking. An admin must also approve a permission that a new version of a plugin adds.
