# ADR-0742. The instance keeps the teams, next to the scoreboard

## Context

In vanilla, teams are part of the scoreboard: selectors, friendly fire and every client read them. `host:display` ([ADR-0364](ADR-0364-scores-and-team-rules.md)) changes only what one player's client shows, so no selector and no damage rule can read it.

## Decision

- The teams are part of the scoreboard of the instance ([ADR-0719](ADR-0719-the-instance-keeps-the-scoreboard.md)). Plugins change them with `host:scoreboard/write` and read them with `host:scoreboard/read`.
- A holder, which is a player's name or an entity's UUID, is in one team at most.
- Without friendly fire, the kernel refuses a player's blow at a member of the same team, and arrows and tridents fly past. Itself counts as a member, as in vanilla. Splash effects still apply.
- A client has each name in one team. A team that `host:display` shows that player, and the teams of outlines and hidden names, hold a name until they end. The edge then puts it back.
- The `/team` and `/teammsg` commands belong to a plugin. The SDK sends a team message to the members who are online on the instance.

## Consequences

- At most 256 teams and 65536 members.
- The teams are per instance and are not saved, as the scoreboard is ([#2185](https://github.com/orewyn/orewyn/issues/2185)).
- There is no `deathMessageVisibility`, and mobs of one team are not allies.
