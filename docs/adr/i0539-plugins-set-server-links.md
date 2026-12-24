# i0539. Plugins set the links of the pause menu

Status: accepted

## Context

The config's `join.server-links` ([ADR i0432](i0432-server-links-and-code-of-conduct.md)) is one list for everyone, sent before the join. Plugins need to add, change and remove links for one player or for everyone while they play ([issue 539](https://github.com/orewyn/orewyn/issues/539)). The client has one list, which each packet replaces.

## Decision

- `host:display/write` gets `server-links` and `clear-server-links` for a player, and `server-links-for-everyone` and `clear-server-links-for-everyone`. A new permission would guard nothing that this one does not.
- A call gives the whole list, under the limits of the config's list. It replaces the config's links; it is not merged with them. An empty list shows none.
- The kernel keeps what each plugin set, for everyone and for each player. A player sees their own links if any plugin set some, else everyone's, else the config's. In each of the two, the last call wins, as for the sidebar.
- A plugin that is disabled or removed takes its links along, and the player sees what is next in that order. A player who leaves loses their own.
- A client that moves to another instance drops plugin links first: the next instance sends only the links that its config has.

## Consequences

- A plugin that wants to keep the config's links beside its own lists them again.
- `ponytail:` what is set lives in the kernel and not across a restart or an instance switch; a plugin sets it again when the player joins. Upgrade path: keep it with the data that follows a player between instances.
