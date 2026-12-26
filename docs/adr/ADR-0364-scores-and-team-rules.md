# ADR-0364. Scores under names, team rules and score texts

## Context

Minigames show numbers under names and in the tab list, stop team mates from pushing each other, hide name tags and put their own text where a sidebar line shows its score.

## Decision

- `host:display` ([ADR-0094](ADR-0094-host-display.md)) has `below-name`, `list-scores`, their `clear-` forms, `ruled-team` and `scored-sidebar`.
- A call of `below-name` or `list-scores` gives all numbers of that place; names that are gone lose theirs. A place is one slot on the client, so the last call wins.
- Team rules are part of the team: a team is stated whole, and `team` sets the vanilla defaults.
- A rule names whom it covers (`always`, `never`, `own-team`, `other-teams`): who sees a name tag, and whom a member pushes. The edge translates to vanilla's "hide for" form of the name tag rule.
- Friendly fire is not a team rule: the instance decides damage, not the client's team.
- The calls need `host:display/write` and change only what one player's client shows. A call gives at most 1024 numbers, and a name is cut to the protocol's limit. The client's scoreboard holds nothing the instance trusts.
