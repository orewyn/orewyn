# 0040. The scope comparison test, and its upgrade to the 0.0.8 harness

Status: accepted

## Context

A plugin declares that it is world-safe. The declaration is true only if the plugin gives the same results at instance scope and at world scope. The published scope test harness comes in 0.0.8.

## Decision

- The integration tests of 0.0.3 run one scenario twice: three players join the lobby and the second moves to the arena. The scenario runs once with the plugin at instance scope (enabled in both worlds) and once at world scope. A world-safe plugin gives each client the same observations (system messages and respawns, in order). A plugin that is not world-safe gives different ones, and the test reports that its scope declaration is wrong.
- `test:world-counter` keys its counter by the world of each event, so it is world-safe. `test:world-leaky` keeps one counter and is not: its third entry is "3 players have entered loam:arena" at instance scope and "1 players ..." at world scope.
- `ponytail:` the comparison lives in the integration tests of `loam-server`. Upgrade path: 0.0.8 moves it into the SDK test harness, which runs any scenario at each declared scope.

## Consequences

The test needs real clients, so it is slower than a unit test. It checks what a player sees, which is what the declaration promises.
