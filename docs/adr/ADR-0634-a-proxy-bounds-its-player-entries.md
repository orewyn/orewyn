# ADR-0634. A proxy bounds its player entries

## Context

A proxy keeps what a game link says about players: the player list of [ADR-0470](ADR-0470-one-player-list-for-a-proxy.md) and the players of other proxies of [ADR-0402](ADR-0402-players-of-other-proxies.md). The list had a count limit only, and the other players had none, so the 8 MiB frame limit was the only bound on one entry.

## Decision

- A proxy keeps at most 10,000 players of other proxies for each game instance, the same as its player list.
- One entry is at most 16 KiB as written on the link, in both places. A signed skin is under 4 KiB.
- An entry over a limit is left out whole. The link stays up. There is no config key.

## Consequences

- A player whose profile properties or list name pass 16 KiB does not show on the other game instances or proxies.
- The worst case for one game instance is about 160 MiB in each of the two places, before the cost of decoding.
