# ADR-2575. Score holders reach a plugin as names

## Context

Vanilla's score holders are names that need not be players, `*` or selectors. A `word` argument cannot hold a selector with spaces, and `resolve` needs `host:commands/run` and answers after the command has returned.

## Decision

A pattern takes `score_holder` or `score_holders`. The instance reads the word as vanilla does, before the method runs, and gives the plugin the names under which the scoreboard keeps the holders: a player's name, the UUID of another entity, or the word itself.

## Consequences

The plugin does not learn whether a name is that of an entity. `*` is every holder with a score on the scoreboard, and `score_holder` refuses it.
