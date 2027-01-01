# ADR-3531. A player waits for the permission plugin

## Context

A permission plugin sets its entries when a player joins ([ADR-3528](ADR-3528-plugins-allow-and-deny-permissions-to-players.md)). While it was slow, trapped or paused, the operator level decided, so a player got back what an admin took.

## Decision

- While plugins have `host:permissions/write`, a player who joins has no permission and runs no command until each of them has set theirs, also with empty lists. What the instance runs at a level of its own still runs, as under a denial of `*`.
- The host raises `orewyn:world/permissions-wanted` at the join, and again for a player who waits, after 1 second and then twice as long each time, up to 1 minute. A manifest with the permission and without this subscription does not load.
- A wait of 5 seconds logs an `orewyn::alert` error that names the plugin, and another only after a minute without one.
- Such a plugin is never paused, and the start stops when it is on and does not load or lacks an approval, as for a required check ([ADR-3521](ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)).
- Unlike a required check it is not critical: a reload that turns it off or removes it drops its entries and its waits, and the operator levels decide again. A reload that adds one asks it about the players who are online, who do not wait.

## Consequences

- A permission plugin that fails locks out the players who join, operators included, but not the console or RCON.
- A plugin that only sets the permissions of some players must still answer for the others.
- A plugin added by a reload that fails leaves the players who are online with what they had.
