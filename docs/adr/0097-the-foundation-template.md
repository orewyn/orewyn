# 0097. The foundation template

Status: accepted

## Context

0.0.9 teaches a plugin that is a foundation and an extension ([ADR 0095](0095-the-plugin-kind-is-a-list.md)). The skills need a template that does it, and the commit checks need a plugin that exercises the kind rules in the integration tests.

## Decision

- `templates/foundation` is a workspace of two crates. `engine` is one plugin with `kind = ["foundation", "extension"]`: it provides both test engine contracts and sets the MOTD on `loam:status/ping`. `caller` is a small extension that calls both contracts and shows the answers in the version text of the server list, because a plugin cannot call its own contracts and the harness has no way to call a contract directly.
- The engine runs at instance scope only. A plugin that handles the server list ping has no world, so the host refuses it at world scope. The harness does not record what a player sees while joining (step 0), so a greeting on `loam:world/player-entered` cannot be observed. Both are noted in the skills.
- `loam::contract!("...@1.0" as name)` gives the module of a contract another name, because the two test engine contracts are both called `api`.
- The harness puts only the plugins of the package under test at the scope that it checks. Siblings stay at instance scope; before, a sibling that did not declare the scope stopped the run.
- `cargo xtask plugins` builds the template with `cargo loam` and copies the code of both crates to `plugins/target/packages/`, so the integration tests of `loam-server` load a real SDK-built foundation and extension and change its manifest.

## Consequences

The template shows the kind rules, two engine contracts and a caller. A foundation that has world or region scope needs a different event than the ping, and the template does not show it.
