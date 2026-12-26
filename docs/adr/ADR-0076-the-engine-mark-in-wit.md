# ADR-0076. A WIT doc comment marks engine contracts

## Context

The code needs to know which contracts the core defines and a plugin implements.

## Decision

- A contract is an engine contract when its WIT doc comment says `orewyn:contract engine exclusive` or `orewyn:contract engine shared`. The generator records the mark in `ContractInfo::engine`, and the output is committed.
- Only WIT in the `wit/` folder of orewyn can carry the mark. The contract generator refuses it in a plugin's own WIT, with a message that says a plugin cannot define an engine contract.
- `ENGINE_CONTRACTS` lists the engine contract IDs, because a manifest is parsed without the generated contract registry. A test fails when the list and the marks differ.
- The test engine contracts `test:engine-motion/api` (exclusive) and `test:engine-collision/api` (shared) live in `wit/deps/`.
- A plugin that provides or calls a contract of the platform gets bindings from `cargo orewyn build` without WIT of its own.

## Consequences

A new engine contract is one WIT file with the mark and one line in the list.
