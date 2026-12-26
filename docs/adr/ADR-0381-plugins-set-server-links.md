# ADR-0381. Plugins set the links of the pause menu

## Context

The config's `join.server-links` ([ADR-0335](ADR-0335-server-links-and-code-of-conduct.md)) is one list for everyone, sent before the join. Plugins need to change links for one player or everyone during play, and the client has one list that each packet replaces.

## Decision

- `host:display/write` has `server-links` and `clear-server-links` for a player, and `server-links-for-everyone` and `clear-server-links-for-everyone`. A new permission would guard nothing that this one does not.
- A call gives the whole list, under the limits of the config's list. It replaces the config's links; it is not merged with them. An empty list shows none.
- The kernel keeps what each plugin set, for everyone and for each player. A player sees their own links if any plugin set some, else everyone's, else the config's. In each of the two, the last call wins.
- A plugin that is disabled or removed takes its links along. A player who leaves loses their own.
- A client that moves to another instance drops plugin links first.

## Consequences

A plugin that wants to keep the config's links beside its own lists them again. `ponytail:` what is set lives in the kernel and not across a restart or an instance switch, so a plugin sets it again when the player joins; the upgrade path is to keep it with the data that follows a player between instances.
