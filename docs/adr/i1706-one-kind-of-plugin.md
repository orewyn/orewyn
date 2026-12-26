# i1706. One kind of plugin

Status: accepted. Replaces [0095](0095-the-plugin-kind-is-a-list.md) and [0097](0097-the-foundation-template.md).

## Context

A manifest named a `kind` for its plugin, `foundation` or `extension` or both, and rules followed from it: only a foundation provided engine contracts, and the templates and skills were sorted by kind. The owner decided: "they're all plugins, their criticality is defined by the behaviours they register/define".

## Decision

- There is one kind of plugin. The manifest has no `kind` key. A manifest that has it loads, and one warning says to remove the key.
- Any plugin may provide engine contracts, hear events, add commands and claim blocks, in any mix. An engine contract is still a contract that the core defines and calls, marked in WIT ([ADR 0096](0096-the-engine-mark-in-wit.md)). Each keeps its exclusive or shared mark, and disabling a plugin disables all the contracts that it provides.
- A native plugin implements `NativePlugin`. It updates only with a restart, because of how it is linked. The host treats its manifest like any other: the kernel gives it the decisions of the events that it subscribes to.
- The templates and skills are named by what the plugin does. `templates/plugin` adds game logic and is the default of `cargo orewyn new`. `templates/provider` is a workspace of two crates: `engine` provides both test engine contracts and handles the server list ping, and `caller` calls both contracts and shows the answers, because a plugin cannot call its own contracts and the harness cannot call a contract directly. The skills are `orewyn-game-logic` and `orewyn-provider`.
- The WIT worlds `plugin` and `logging-plugin` are the worlds of a plugin that needs no more, and the features of `orewyn-sdk` have the same names.

## Consequences

An author does not declare what the code already shows. A plugin that provides an engine contract and hears events needs no extra line. What makes a plugin critical comes from what it registers ([#1702](https://github.com/orewyn/orewyn/issues/1702)). A crate that names the feature `extension` or `logging-extension` must take the new name.
