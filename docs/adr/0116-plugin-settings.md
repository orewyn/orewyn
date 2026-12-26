# 0116. Plugin settings in the instance config

Status: superseded by [0580](0580-a-folder-for-each-plugin.md)

## Context

A plugin needs values that the admin sets: a moderation plugin's thresholds, a lobby's spawn text ([player control milestone](../milestones/player-control.md)). Plugins have no files ([principles](../design/principles.md)), and the instance config already has a table for each plugin ID.

## Decision

- `[plugins."<id>".settings]` holds the plugin's settings. Values are strings, numbers, booleans, dates and lists of them; the config reads each as text (a list as its items separated by commas). A nested table is refused at start.
- The host contract `host:settings/read@0.1.0` (`get`, `keys`), with the permission of the same name, answers from the caller's own table, then the tables of its parent IDs for keys it does not set. A plugin cannot name another ID. Both functions may run in decide.
- The SDK wraps it as `ctx.setting`, `ctx.setting_as::<T>` and `ctx.setting_keys`.
- `ponytail:` the settings are read at start only; a change needs a restart. Upgrade path: hand the new settings to the kernel with the swap of a reload, at a tick boundary, so replays stay exact.

## Consequences

Admins tune plugins in one file. Settings are untyped text, so each plugin parses and checks its own values; a typed schema in the manifest could check them at start later.
