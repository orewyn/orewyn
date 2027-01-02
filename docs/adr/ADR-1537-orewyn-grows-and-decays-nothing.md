# ADR-1537. Orewyn grows and decays nothing

## Context

[ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md) gives growth, decay, oxidation and dripstone to plugins. `fallow:growth` and `fallow:copper` now do all that Orewyn's copy did.

## Decision

The copy goes, with the farmland that a landing player trampled and the switches `vanilla:growth` and `vanilla:copper`, which a config is now refused for. Support stays: what loses what held it still breaks, and farmland or a path under a solid block still turns to dirt. The ice, snow and filled cauldrons of the weather stay until a decision says who owns them.

This amends [ADR-3500](ADR-3500-a-family-whose-clicks-left-needs-no-recorded-case.md): the families that only hold those support rules are exempt from a recorded case too, and `support.rs` covers them.

## Consequences

Without a plugin a random tick changes only lit redstone ore. This replaces [ADR-0213](ADR-0213-growth-and-decay.md). A plugin that stopped a trample through `orewyn:player/step-on-block` uses `orewyn:block/fade`.
