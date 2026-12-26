# ADR-0080. A change updates the affected skills in the same commit

## Context

Skills that drift teach agents APIs that do not exist.

## Decision

A change to the SDK, `cargo-orewyn`, the templates, the manifest, WIT contracts or the SDK guides updates the affected skills in the same commit. `cargo xtask skills` names them. A kind of plugin work that no skill covers gets a new skill or section with the change that builds it.
