# ADR-0594. One kind of plugin

## Context

What a plugin does and how critical it is follow from what it registers, so it has no kind to declare.

## Decision

- There is one kind of plugin. The manifest has no `kind` key. A manifest that has it loads, with one warning to remove the key.
- Any plugin may provide engine contracts, hear events, add commands and claim blocks, in any mix. An engine contract is a contract that the core defines and calls, marked in WIT ([ADR-0076](ADR-0076-the-engine-mark-in-wit.md)). Each keeps its exclusive or shared mark, and disabling a plugin disables all the contracts that it provides.
- A native plugin implements `NativePlugin`. It updates only with a restart, because it is linked in. The host treats its manifest like any other.
- Templates and skills are named by what the plugin does. `templates/plugin` adds game logic and is the default of `cargo orewyn new`. `templates/provider` is a workspace of two crates, `engine` and `caller`, because a plugin cannot call its own contracts and the harness cannot call a contract directly. The skills are `orewyn-game-logic` and `orewyn-provider`.
- The WIT worlds `plugin` and `logging-plugin` are those of a plugin that needs no more, and the features of `orewyn-sdk` have the same names.
