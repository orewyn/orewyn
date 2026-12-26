# 0095. The plugin kind is a list

Status: superseded by [i1706](i1706-one-kind-of-plugin.md)

## Context

A manifest had `kind = "foundation"` or `kind = "extension"`, and the design said a plugin is one or the other. A developer who writes an engine part and the game logic around it had to ship two plugin IDs. The owner asked on 2026-12-21 for one plugin that is both, and for one plugin that provides several engine contracts.

## Decision

- `kind` takes a string or a list of `foundation` and `extension`. A string is a list of one, so every manifest that exists still parses. An empty list or a repeated entry is an error that names the plugin.
- A plugin with `foundation` in its kind provides at least one engine contract. A plugin that provides an engine contract has `foundation` in its kind. A foundation can provide any number of engine contracts and other contracts beside them. `orewyn-plugin` checks both rules when it parses the manifest, so the host and `cargo orewyn build` refuse a bad manifest with the same message.
- A plugin with `foundation` in its kind and no `worlds` setting runs in every world ([ADR 0036](0036-default-world-selection-for-extensions.md)). An engine contract must be there wherever the engine runs.
- A plugin with `extension` in its kind is WebAssembly. A native plugin must have the kind `foundation` alone, and the host refuses another one at the start.
- Each engine contract keeps its own exclusive or shared mark. Two providers of an exclusive engine contract stop the start, and the message names both plugins and the contract. Disabling a plugin that provides several engine contracts disables all of them, and its hard dependents with them.
- `orewyn-plugin` keeps the list of engine contract IDs (`ENGINE_CONTRACTS`), because a manifest is parsed without the generated contract registry. A test in `orewyn-host` fails when the list and the marks in WIT differ.
- ponytail: `test:greeter/api`, the contract of the plugin host's own tests, is also marked as an engine contract. Many test fixtures are WebAssembly or native foundations that provide it, and they would otherwise have to change their kind. Upgrade path: when the overworld milestone adds the first real engine contract, move those fixtures to the test engine contracts and remove the mark from the greeter.

## Consequences

One plugin ID can hold the engine and the game logic. An admin cannot turn one off without the other; the skills teach several IDs under one parent for that case. A foundation that has no engine contract is now an error, so a test plugin that wants the all-worlds default needs an engine contract.
