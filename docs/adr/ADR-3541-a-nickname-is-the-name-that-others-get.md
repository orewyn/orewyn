# ADR-3541. A nickname is the name in the profile that others get

## Context

A client draws the name above a head from the profile that it got in the tab list, and matches teams, scores and name tag rules by that name. Plugins could rename the tab list entry only.

## Decision

- `host:players/nickname` gives a player one nickname, until the player quits or the plugin that gave it stops. The last plugin wins. It has a permission of its own, since a nickname can be used to pose as someone.
- Every other client gets a profile with the nickname in place of the account name: it takes the old entry away, adds the new one and spawns the player again, which takes one tick. The skin and the UUID stay.
- The kernel keeps the account name as the key of everything. A player's edge replaces it with the nickname in the teams and scores that it sends. While someone wears a name, the edge leaves that name out of teams and scores that mean somebody else.
- The player's own client keeps the account name, which it has from its login.
- A nickname is 1 to 16 visible ASCII characters, as an account name, and not the account name or nickname, in any case, of another player who is online. One who joins with a nickname as account name takes it from its wearer.
- Death messages, advancement announcements, the server list and Query show the nickname. Commands, selectors, access lists, logs and the player data keep the account name, so that `/ban` or `/op` never reaches the player who wears someone else's name.
- Orewyn checks no text of its own here: a nickname that a player types is command text, which moderation plugins check ([ADR-3525](ADR-3525-commands-without-free-text-need-no-answer.md)).

## Consequences

- A client suggests nicknames for player arguments, and a command with one finds nobody.
- A plugin writes the nickname into chat itself, with `format` of `orewyn:player/chat`.
- A nickname can be the account name of a player who is offline.
- Uniqueness holds on one instance. Behind a proxy, a player on another instance can have the same name in the tab list.
- A team of an NPC with the name that a player wears does not reach clients while the player wears it.
