# 0093. The SDK is a preview until 0.7.3

Status: accepted

## Context

The API freeze is in 0.7.3 and a published crate version cannot be taken back.

## Decision

- Every SDK page starts with "Preview: this API changes before 0.7.3." A check enforces it.
- 0.0.8 does not publish to crates.io. Plugins use git dependencies on the orewyn repository, pinned by `rev`. Publishing waits for the freeze or for a decision of the owner.

## Consequences

Plugin authors must pin a `rev` and expect changes in each 0.x release.
