# ADR-0075. The host accepts contracts that plugins define

## Context

A plugin must be able to define, provide and consume its own contract ([ADR-0071](ADR-0071-plugin-defined-contracts-and-where-bindings-go.md)).

## Decision

- A manifest that lists under `[provides]` a contract the host does not know defines it. It has one provider (exclusive), and its version must equal that of its WIT package.
- The provider is registered for dynamic calls only.
- An unknown contract can be imported when the manifest requires it or lists it as optional. An optional contract that nobody provides makes calls fail, and the consumer falls back; a required one that nobody provides stops the plugin with "unknown contract".
- No function of a plugin-defined contract is read-only, so a decide handler cannot call it; a system (`#[orewyn::tick]`) can.

## Consequences

A provider whose export names another version than its manifest is refused at the first call, with "the plugin exports no ...".
