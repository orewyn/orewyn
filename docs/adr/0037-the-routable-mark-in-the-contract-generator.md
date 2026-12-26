# 0037. The routable mark in the contract generator

Status: accepted

## Context

A call to a plugin that runs at world scope must reach the copy of the right world. The call must look the same to the caller as a call to an instance-scope provider.

## Decision

- The generator marks a contract function routable when one of its parameters is a host handle, because every handle belongs to a world (a world handle, or a player in its current world). The marks are in `ContractInfo::functions` of each generated module, and the output is committed and checked by `cargo xtask contracts --check`.
- A plugin can run at world scope as a provider only if every function of every contract it provides is routable. Otherwise the start stops, and the message names the plugin, the contract and the function.
- At run time the provider of a world-scope plugin is a router. It resolves the first handle of the arguments to a world, finds the copy of that world, and calls it. If there is no such copy (the plugin is not enabled there, or the world has not started yet) the call returns `unavailable in this world`.
- A call into a copy that is in a call fails with `busy`, as in the instance plugins milestone. A copy cannot call another copy of its own plugin; copies use the message bus.
- `ponytail:` the router takes the first handle only. Upgrade path: when `entity` and `block` handles exist (the worlds milestones), a function with handles of several worlds is refused by the generator.

## Consequences

Callers do not change. A contract author learns at generation time which functions can run at world scope.
