# ADR-3673. The core neither waxes, scrapes nor cleans copper

## Context

`fallow:copper` now does all of it ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)). The hook `lightning-strike` returns whether a plugin took a strike, and that answer only stopped the cleaning of the core ([ADR-3411](ADR-3411-plugins-claim-lightning-strikes.md)).

## Decision

The core's copy of waxing, scraping and cleaning goes. The hook keeps its shape, and the core does not read its answer.

## Consequences

Without a plugin, honeycomb, an axe and lightning leave copper as it is. The answer of the hook can go at the next break of the plugin contract.
