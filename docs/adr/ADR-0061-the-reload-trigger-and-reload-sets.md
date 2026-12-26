# ADR-0061. Poll for changes and apply them as reload sets

## Context

An admin changes plugin files and the config while the instance runs.

## Decision

- A watcher thread looks at `plugins.dir` (`*.wasm`: name, size, modification time, then the hash) and the config file every `plugin-reload.poll-ms`. `ponytail:` upgrade to file system events if polling shows in a benchmark.
- A change starts a window of `plugin-reload.debounce-ms`, restarted by each new change. What changed in it is one reload set: packages changed, added or removed, and changed toggles, approvals and bands.
- The watcher reads the new manifests, checks the whole set against the live plugins ([ADR-0063](ADR-0063-component-versions-and-the-reader-rule.md)), compiles and links off the tick thread. A refusal logs the reason, changes nothing and is not retried until a new change.
- The set applies at the next tick boundary ([ADR-0066](ADR-0066-rollback-and-the-reload-budget.md)).
- A change to a native plugin, or its toggle, is dropped from the set with a log line that says it applies at the next start.
- `plugin-reload.enabled = false` turns the watcher off. An instance started without a config file path watches the plugin directory only.

## Consequences

A change takes up to `poll-ms + debounce-ms` to apply. A half-written package is a refused set, not a crash.
