# i1049. Plugins read plugin versions and the instance name

Status: accepted

## Context

`host:instance/read` gives plugin IDs only ([ADR i0536](i0536-facts-about-the-running-instance.md)). A plugin that watches for regressions cannot name a plugin update, and instances that share a database have no name that a plugin can read.

## Decision

- The same contract and permission gain `plugin-versions` and `instance-name`. `plugins` keeps its text, so its readers do not change.
- `plugin-versions` is `id version` on each line, sorted by ID. A reload publishes it again.
- The instance name is `cluster.name`, the name that an instance already has in a cluster. A standalone instance may set it too. There is no second name key.
- A replay takes both from the recorded plugins and its config, as it takes offline mode.

## Consequences

A plugin can name an update and the instance it runs on. A standalone instance without `cluster.name` still has no name.
