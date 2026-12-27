# ADR-0712. The instance keeps one scoreboard, and plugins change it

## Context

Selectors, commands and every player share vanilla's scoreboard. `host:display` ([ADR-0364](ADR-0364-scores-and-team-rules.md)) changes only what one player's client shows, so no selector can read it.

## Decision

- The instance keeps one scoreboard: objectives, scores, triggers and display slots. Plugins change it with `host:scoreboard/write` and read it with `host:scoreboard/read`.
- A change applies after the plugin calls of the tick, in the order asked. The kernel alone changes the scoreboard, and a read sees what the last changes left.
- The changes of one tick reach a client as one command, so that a large scoreboard does not fill its queue.
- As vanilla, a client holds only the objectives that a slot shows. A sidebar or numbers that `host:display` shows one player take that slot until the plugin clears them. A player's own sidebar also holds back the team sidebars, which a client would draw over it.
- A trigger is an objective that is used once for each time it is enabled. The use is one change (`take-trigger`), so two uses in one tick count once. The `/trigger` command belongs to a plugin.
- There are no other criteria: a plugin counts deaths or kills from events.
- The selector option `scores` reads it. A holder is a player's name or an entity's UUID.

## Consequences

- At most 256 objectives and 65536 scores.
- Objective names that start `orewyn_` are reserved.
- The scoreboard is not saved yet, and it is empty after a start ([#2185](https://github.com/orewyn/orewyn/issues/2185)).
- The scores of a dead entity stay until a plugin removes them ([#2186](https://github.com/orewyn/orewyn/issues/2186)).
- A change that cannot apply is logged, because the call has returned by then.
