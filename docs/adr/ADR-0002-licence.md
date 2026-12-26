# ADR-0002. License the code under MIT and exclude vanilla data

## Context

orewyn needs data from the vanilla game (registries, tags, packet IDs), which is Mojang's work.

## Decision

orewyn code is MIT. Vanilla data, including fixtures such as captured traffic, lives in `data/vanilla/`, is excluded from the licence and carries its own `NOTICE`.

## Consequences

Users know which files they may reuse under MIT.
