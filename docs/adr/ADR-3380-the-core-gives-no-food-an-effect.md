# ADR-3380. The core gives no food an effect and no click of a tool a meaning

## Context

What food gives, what tools and hands do to blocks and what a projectile does to a block are a plugin's ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)). Hoppers and droppers of the core still put items into composters.

## Decision

The core times the use of a food and uses it up, and a potion gives its effects. It gives no food an effect. A click with a tool or with an item on a composter, a campfire or a light block, and a projectile that hits a block, do nothing of vanilla's unless a plugin says so.

A composter keeps vanilla's chance for what the movers of the core put in, and it still ripens. Both leave with those movers. Its family is exempt from a recording ([ADR-3500](ADR-3500-a-family-whose-clicks-left-needs-no-recorded-case.md)).

## Consequences

Without a plugin an eaten golden apple is gone and gives nothing. A burning arrow primes no TNT and a thrown item rings no bell. A target block and a big dripleaf still answer a hit, which is redstone.
