# 0283. Every plugin that users install has a README

Status: accepted

## Context

How to configure a plugin was spread over the guides, the example configs, comments in
`orewyn.toml` and the source. Some plugins had it nowhere.

## Decision

Each package of `plugins/example/` and `plugins/anticheat/` has a `README.md` next to its
`orewyn.toml`, written for the person who runs an instance: install, permissions, configuration and
settings. `cargo xtask check` fails when the file is missing or does not name each plugin ID of
the package. The test plugins of `plugins/test/` are fixtures of the host and are left out.

## Consequences

A new plugin cannot land without its README. The check does not know whether the settings in the
text are still right: a change to a setting updates the README in the same commit.
