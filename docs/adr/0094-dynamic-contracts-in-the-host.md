# 0094. The host accepts contracts that plugins define

Status: accepted

## Context

Until the hot reload milestone the host knew only the contracts compiled into it from `wit/`: the linker refused an import of any other contract, and the registry refused to register a provider for one. A plugin could therefore not define, provide and consume its own contract, which the Rust SDK milestone requires ([ADR 0089](0089-plugin-defined-contracts-and-where-bindings-go.md)). The owner approved a minimal host change on 2026-12-21.

## Decision

- A manifest that lists a contract under `[provides]` and that the host does not know defines it. Such a contract has one provider (exclusive) and the version of the manifest entry, which must equal the version of its WIT package.
- `Registry::insert_plugin_defined` registers the provider for dynamic calls only. There is no typed trait: only WebAssembly plugins call it.
- The linker allows an import of an unknown contract when the manifest requires it or lists it as optional. The dependency graph treats a contract that a manifest lists as optional as defined, even when nobody provides it: the calls then fail and the consumer falls back. A contract that is only required and that nobody provides still stops the plugin with an "unknown contract" error.
- A plugin-defined contract has no routable functions, so its provider runs at instance scope only.
- No function of a plugin-defined contract is read-only, so a decide handler cannot call it; a system (`#[orewyn::tick]`) can. The `contract` template shows this ([ADR 0092](0092-templates.md)).

## Consequences

Plugins can extend the platform with contracts. Calls cost the same as for a built-in contract. A provider whose export names a different version than its manifest is refused at the first call, with "the plugin exports no ...".
