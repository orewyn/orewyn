# 0096. The engine mark in WIT

Status: accepted

## Context

"Engine contract" was a word in the design with no mark in the code. The kind rules ([ADR 0095](0095-the-plugin-kind-is-a-list.md)) need to know which contracts the core defines and a foundation implements.

## Decision

- A contract is an engine contract when its WIT doc comment says `orewyn:contract engine exclusive` or `orewyn:contract engine shared`. The generator records the mark in `ContractInfo::engine`, as it records the routable mark ([ADR 0037](0037-the-routable-mark-in-the-contract-generator.md)), and the output is committed.
- Only WIT in the `wit/` folder of orewyn can carry the mark. The contract generator refuses it in a plugin's own WIT, so `cargo orewyn build` fails with a message that says a plugin cannot define an engine contract.
- The agent skills milestone adds two test engine contracts: `test:engine-motion/api` (exclusive) and `test:engine-collision/api` (shared). They live in `wit/deps/test-engine-motion` and `wit/deps/test-engine-collision`, because the WIT parser reads packages from `deps/`; the `wit/test/` folder keeps its event sidecar files. The overworld milestone adds the first real engine contract.
- A plugin that provides or calls a contract of the platform (not defined in its own WIT) gets bindings from `cargo orewyn build` without having WIT of its own.

## Consequences

The mark and the list in `orewyn-plugin` must agree; a test checks it. Each new engine contract is one WIT file with the mark and one line in the list.
