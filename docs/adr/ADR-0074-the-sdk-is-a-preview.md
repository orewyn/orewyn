# ADR-0074. The SDK is a preview until the API freeze

## Context

A published crate version cannot be taken back.

## Decision

Every SDK page starts with "Preview: this API can still change.", which a check enforces. The SDK is not published to crates.io; plugins use git dependencies on the orewyn repository, pinned by `rev`, until the API freeze.

## Consequences

Plugin authors must pin a `rev` and expect changes before the freeze.
