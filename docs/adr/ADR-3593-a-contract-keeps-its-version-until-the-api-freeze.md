# ADR-3593. A contract keeps its version until the API freeze

## Context

A contract of Orewyn can change between two builds while its version stays the same. Until the API freeze a plugin is pinned to one build by `rev` ([ADR-0074](ADR-0074-the-sdk-is-a-preview.md)), so a version for each change would promise a compatibility that nothing provides, and would need a check of its own.

## Decision

- Until the API freeze, a change to a contract of Orewyn leaves the version of its WIT package as it is, also when a release shipped the contract.
- Until then, a plugin package is supported only on the build of Orewyn that it was built with.
- The API freeze gives each contract its first stable version. From then on, each change to a contract raises its version, and a check enforces it.
- After the freeze, a contract can still break, but only in a new major version of Orewyn, and the contract then gets a new major version. Any other change is a new minor version of the contract that keeps old plugins working.
- A contract that a plugin defines is not covered: its author chooses its version.

## Consequences

- An admin who upgrades Orewyn before the freeze also needs plugins that were built with the new build.
- The version of a contract does not tell two builds apart. A load error about a package of another build names the build, not the contract version.
- A package of another build can load when the types that it uses are the same, also when what a call does has changed. Nothing detects that before the freeze.
