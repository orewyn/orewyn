# 0671. The test plugins live in test/plugins

Status: accepted

## Context

The test plugins were in `test/plugins/`, under a top-level `plugins/` folder that held nothing else once the example plugins ([ADR 0525](0525-no-example-plugins.md)) and the anti-cheat ([ADR 0640](0640-the-anti-cheat-moves-to-assay.md)) had left. The owner asked for test crates to move into `test/`.

## Decision

The plugin workspace is `test/plugins/`, one folder for each plugin directly below it. It stays outside the root workspace, as [ADR 0031](0031-test-plugins-outside-the-workspace.md) says, and `cargo xtask plugins` writes the packages to `test/plugins/target/packages/`.

## Consequences

The root has no folder that looks like a place to install plugins. Every plugin moved, since a test or benchmark uses each of them. ADRs and milestones that name `plugins/` keep the old path as history. The folder of an instance that holds its plugins (`plugins.dir`, `plugins/` by default) does not change.
