# Scores under names, team rules and score texts

Status: accepted. Issue: [#517](https://github.com/orewyn/orewyn/issues/517).

## Context

`host:display` had a sidebar and teams with a prefix, a suffix, a colour and members ([ADR 0118](0118-host-display.md)). Minigames also show a number under names and in the tab list, stop team mates from pushing each other, hide name tags and put their own text where a sidebar line shows its score.

## Decision

- New functions, so that built plugins keep working: `below-name`, `list-scores` and their `clear-` forms, `ruled-team` and `scored-sidebar`.
- A call of `below-name` or `list-scores` gives all numbers of that place; names that are gone lose theirs. A place is one slot on the client, so the last call wins, as for the sidebar.
- Team rules are part of the team, not a call of their own: a team is stated whole, and `team` sets the vanilla defaults.
- A rule names whom it covers (`always`, `never`, `own-team`, `other-teams`): who sees a name tag, and whom a member pushes. Vanilla names the name tag rule the other way round (hide for), and the edge translates.
- Friendly fire is not a team rule: the server decides damage, not the client's team.

## Security

The calls need `host:display/write` and change only what one player's client shows. A call gives at most 1024 numbers, and a name is cut to the protocol's limit; the client's scoreboard holds nothing the server trusts. No packet handler, file reader, listener, queue or config key is added.
