# 0002. Workspace layout with one purpose per crate

Status: accepted

## Context

Later milestones add plugins, a proxy mode and more protocol variants. Each needs a clear place, and the Java protocol must not leak into code that later variants share.

## Decision

The workspace has these crates: `orewyn-protocol` (primitive types, NBT, text, generated codecs), `orewyn-net` (listener, framing, compression, encryption), `orewyn-auth` (Mojang session check), `orewyn-edge` (connection state machine), `orewyn-config` (config file), `orewyn` (the binary and integration tests), `orewyn-testclient` (a client on the generated codecs), and `xtask` (codegen, data extraction, docs). Each crate README states its purpose, public API and forbidden dependencies.

## Consequences

Dependency direction is visible in the Cargo manifests. Adding a crate needs a new ADR.
