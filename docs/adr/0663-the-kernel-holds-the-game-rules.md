# 0663. The kernel holds the game rules

Status: accepted

## Context

[ADR 0186](0186-the-game-rule-registry.md) made the registry of game rules in `orewyn::vanilla::rules`, and nothing read it. The kernel applies most rules, and block behaviours read some. The kernel must not depend on `orewyn-vanilla`, and a behaviour sees only a `BlockView`.

## Decision

- The registry is `orewyn_shared::world::game_rules`, beside `BlockView`; `orewyn::vanilla::rules` re-exports it.
- `BlockView::game_rules` gives the rules of the world, vanilla's defaults unless a view says otherwise.
- The kernel reads the rules of a world the first time it needs them, through `orewyn::model::rules::SavedRules`, and writes them when one changes. Worlds of one save share them.
- The config key `tick.random-tick-speed` is the starting value of `random_tick_speed` for a world with no saved rules.

## Consequences

A behaviour reads a rule with no new argument. A save made by vanilla keeps its own `random_tick_speed`, whatever the config says. A replay does not record the rules and starts from the defaults.
