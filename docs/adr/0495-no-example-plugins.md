# ADR 0495: No example plugins in the repository

Status: accepted
Date: 2026-12-23

## Context

`plugins/example/` held seven plugins (status, flat, lobby, lucky-block, mob-arena, bedwars and skyblock) and `examples/` held two configurations that ran them. The owner asked for all of them to go, the lobby included.

## Decision

Delete `plugins/example/` and the configurations that needed it. Plugin authors learn from the templates, the skills and the SDK guides, which carry their own code. What the tests, the benches and the host benchmarks used from the examples is now a test plugin: `test:status`, `test:flat` and, for what a generator puts into a chunk, the new `test:islands`. The anti-cheat is a first-party plugin, not an example, and stays.

## Consequences

The tests of the examples' own behaviour went with them. `cargo xtask templates` no longer runs `cargo orewyn test` in an example folder. ADRs and milestones that name an example keep the name as history. This supersedes the parts of ADR 0283 and ADR 0217 about the example plugins.
