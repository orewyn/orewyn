# ADR-0241. The test plugins live in test/plugins

## Context

The test plugins are not for installation, so no folder at the root may look like a place to install plugins.

## Decision

The plugin workspace is `test/plugins/`, one folder for each plugin directly below it. It stays outside the root workspace. `cargo xtask plugins` writes the packages to `test/plugins/target/packages/`.

## Consequences

The folder of an instance that holds its plugins (`plugins.dir`, `plugins/` by default) is a different thing.
