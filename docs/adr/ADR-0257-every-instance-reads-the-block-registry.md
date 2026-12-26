# ADR-0257. Every instance reads the block registry

## Context

A reload changes which plugins run, and a temporary world is made while the instance runs, so the worlds of the config do not say whether blocks will be needed.

## Decision

Every instance reads the block and biome registries, the block behaviour and the physics at start, whatever its worlds and templates are.

## Consequences

A plugin can name block states and build in a void temporary world on every instance. An instance with only void worlds uses more memory than it needs when nothing builds.
