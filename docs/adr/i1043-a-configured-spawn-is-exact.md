# i1043. A spawn point that the config names is exact

Status: accepted

## Context

Vanilla spreads new players, and dead ones without a bed, around the world spawn by the game rule `respawn_radius`, 10 by default ([#1043](https://github.com/orewyn/orewyn/issues/1043)). orewyn also has a world's `spawn` setting, which vanilla has no like of: an admin writes it to put players on one point, such as a lobby platform.

## Decision

In a world whose config sets `spawn`, players appear on that point. Elsewhere, with the spawn point of a generator or a save, or one set in the game (`setworldspawn`, a plugin), they are spread as vanilla spreads them. Only survival and creative players are spread, and only in a world with sky light.

## Consequences

A configured lobby needs no game rule to be exact. An admin who wants a spread around a configured point sets it in the game instead. Under a ceiling there is no spread yet.
