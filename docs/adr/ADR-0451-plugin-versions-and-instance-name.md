# ADR-0451. Plugins read plugin versions and the instance name

## Context

`host:instance/read` gives plugin IDs only ([ADR-0380](ADR-0380-facts-about-the-running-instance.md)). A plugin that watches for regressions must name a plugin update and the instance it runs on.

## Decision

- The same contract and permission have `plugin-versions` and `instance-name`. `plugins` keeps its text.
- `plugin-versions` is `id version` on each line, sorted by ID. A reload publishes it again.
- The instance name is `cluster.name`; a standalone instance may set it too. There is no second name key.
- A replay takes both from the recorded plugins and its config.

## Consequences

- A standalone instance without `cluster.name` has no name.
