# 0075. The performance preset moves first-party region-safe foundations to region scope

Status: accepted

## Context

`[plugins] preset = "performance"` is meant to put region-safe plugins at region scope without a line of config for each.

## Decision

- First-party means a plugin of kind `foundation`. An extension is third-party and is not moved.
- The preset applies to a plugin that declares `region` in `[scaling] safe` and has no `scope` in the config. An explicit `scope` always wins.
- The default preset is `none`.

## Consequences

There is no signature or origin check for first-party yet; the kind decides. The worlds milestones may tie the meaning to packages that ship with the server.
