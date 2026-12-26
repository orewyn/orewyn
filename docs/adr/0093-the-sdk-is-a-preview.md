# 0093. The SDK is a preview until the API freeze

Status: accepted

## Context

The API freeze is a later milestone, and a published crate version cannot be taken back.

## Decision

- Every SDK page starts with "Preview: this API can still change." A check enforces it.
- The Rust SDK milestone does not publish to crates.io. Plugins use git dependencies on the orewyn repository, pinned by `rev`. Publishing waits for the freeze or for a decision of the owner.

## Consequences

Plugin authors must pin a `rev` and expect changes in each release before the freeze.
