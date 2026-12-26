# 0076. The instance polls for changes; changes form reload sets

Status: accepted

## Context

An admin replaces a plugin file, or edits a toggle, a permission or a scope in the config, while the instance runs. Something has to notice. The owner settled the trigger on 2026-12-20: the instance polls `plugins.dir` and the config file; a `reload` command waits for the console in the operations milestone.

## Decision

- A watcher thread looks at `plugins.dir` (`*.wasm`: name, size, modification time, then the package hash when those change) and at the config file once per `plugin-reload.poll-ms`. `ponytail:` polling costs one `stat` per package per second; upgrade to file system events (ADR 0009 applies to the dependency) or to the console command of the operations milestone if that shows in the benchmark.
- A change that is seen starts a window of `plugin-reload.debounce-ms`. Each new change restarts the window. When it closes, everything that changed is one reload set: changed, added and removed packages, and changed toggles, approvals, scopes, worlds and bands of the config.
- The watcher builds the set off the tick thread: it reads the new manifests, checks the whole set against the live plugins ([ADR 0080](0080-component-versions-and-the-reader-rule.md) and the checks of the instance plugins and event pipeline milestones), compiles the packages through the cache and links the new code. A refusal logs the reason and changes nothing. The watcher does not retry the same files: it remembers the fingerprint of what it refused, and only a new change starts a new set.
- The set goes to the kernel, which applies it at the next tick boundary ([ADR 0083](0083-rollback-and-the-reload-budget.md)). The watcher learns the result from a reply and logs it. It keeps its picture of the live plugins only after a successful apply.
- A change to a native foundation, or a toggle of one, is dropped from the set with a log line that says it applies at the next start.
- `plugin-reload.enabled = false` turns the watcher off. The config path comes from the binary (`--config`); an instance started without a file path watches the plugin directory only.

## Consequences

An admin needs no command and no signal. The cost is up to `poll-ms + debounce-ms` of latency. A half-written file is read again after the debounce window; a package that fails to parse is a refused reload set, not a crash.
