# 0712. Every instance reads the block registry

Status: accepted

## Context

An instance whose configured worlds were all void, and that had no template, skipped the vanilla registries, block behaviour and physics. A plugin there could not name a block state, and its temporary worlds had no chunks. Which plugins an instance runs can change with a reload, and a temporary world is made while the instance runs.

## Decision

Every instance reads the block and biome registries, the block behaviour and the physics at start, whatever its worlds and templates are.

## Consequences

A plugin can name block states and build in a void temporary world on every instance. A start with only void worlds uses more memory: the resident memory of a release build with one void world and no plugin went from 31 MB to 106 MB, measured once from `/proc` on Linux. If that matters for an instance that never builds, the registries can be read when the first plugin that may use blocks loads, also at a reload.
