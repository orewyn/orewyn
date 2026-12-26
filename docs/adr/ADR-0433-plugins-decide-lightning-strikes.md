# ADR-0433. Plugins decide lightning strikes

## Context

The kernel runs lightning ([ADR-0427](ADR-0427-the-kernel-runs-lightning.md)), and a plugin must be able to protect an area.

## Decision

- Every bolt goes through one place in the kernel, which raises `orewyn:world/lightning-strike` with the block and the cause (weather, channeling, command or trap).
- As for portals ([ADR-0244](ADR-0244-plugins-decide-portal-travel.md)), a strike that no plugin watches happens at once and a watched one waits for the next tick.
- A cancel drops the whole strike: the bolt, the skeleton trap of a storm strike and the thunder of a trident.
- The advancement triggers follow vanilla: `lightning_strike` when a bolt goes out, for players within 256 blocks, with the nearby entities that it did not hit; `channeled_lightning` when a trident's bolt hits.

## Consequences

- A watched strike is one tick late.
