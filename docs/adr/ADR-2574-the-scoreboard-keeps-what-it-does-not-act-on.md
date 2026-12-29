# ADR-2574. The scoreboard keeps criteria, number formats and display names, and counts nothing

## Context

A vanilla world has objectives with criteria, number formats and display auto-update, and scores with a display name and a number format. Plugins that provide `/scoreboard` must read and set them. [ADR-0719](ADR-0719-the-instance-keeps-the-scoreboard.md) has no criteria, and [ADR-0740](ADR-0740-the-scoreboard-is-saved-in-vanilla-s-file.md) keeps these values in the file without using them.

## Decision

- The scoreboard of the instance holds all of them. Clients see the number formats and display names, and the file keeps them in vanilla's form.
- Orewyn counts no criterion and follows no display auto-update. Both are vanilla behaviour, which plugins provide. `trigger` stays the one criterion that the instance acts on.
- `set-objective` keeps the number format, the display auto-update and, unless its trigger flag changes it, the criterion. Each of these has its own call, so a plugin that sets an objective at each start loses nothing.
- A styled number format holds the colour and styles of one text.
- A display name or number format from a plugin is at most 1024 bytes. A file may hold longer ones.
- A format that orewyn cannot read stays in the file until a plugin sets one.

## Consequences

- An objective with a criterion such as `deathCount` counts only while a plugin counts it.
- With display auto-update, the plugin that changes a score sets its display name.
- A plugin cannot remove a format that orewyn cannot read without setting another first.
