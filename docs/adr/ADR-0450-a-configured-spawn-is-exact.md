# ADR-0450. A spawn point that the config names is exact

## Context

Vanilla spreads new players, and dead ones without a bed, around the world spawn by the game rule `respawn_radius`, 10 by default. An admin writes a world's `spawn` setting to put players on one point, such as a lobby platform.

## Decision

In a world whose config sets `spawn`, players appear on that point. With the spawn point of a generator or save, or one set in the game (`setworldspawn`, a plugin), they are spread as vanilla spreads them. Only survival and creative players are spread.

## Consequences

- An admin who wants a spread around a configured point sets it in the game.
- There is no spread under a ceiling or without sky light.
