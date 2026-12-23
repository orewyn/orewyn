# 0003. MIT for code, vanilla data excluded

Status: accepted, amended by 0012 (vanilla data is no longer committed)

## Context

orewyn needs some data from the vanilla game (registries, tags, packet IDs). That data is Mojang's work.

## Decision

orewyn code is MIT. `data/vanilla/` is excluded from the licence and carries its own `NOTICE`. Test fixtures that contain vanilla data, such as captured traffic, live in `data/vanilla/` too.

## Consequences

Users of the code know which files they may reuse under MIT. The data tool regenerates `data/vanilla/` from official Mojang downloads.
