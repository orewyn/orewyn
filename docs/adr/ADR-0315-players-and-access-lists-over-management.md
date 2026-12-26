# ADR-0315. The management protocol manages players and access lists through one store

## Context

A management client reads and changes the whitelist, operators, bans and IP bans, lists and kicks players, and is told of each change, however it was made ([ADR-0253](ADR-0253-the-management-protocol.md)).

## Decision

- **One store.** Each call changes a list of the access store ([ADR-0156](ADR-0156-the-access-lists.md)) under one lock, so a login never sees half of a `/set` or `/clear`. It runs in a tick, as a recorded input.
- **Notices come from the store.** It compares the lists before and after each change and sends what differs, so a command, RCON and a client are told alike. The kernel sends joins and leaves through the same channel. The comparison is skipped when no client listens. A client that falls 1024 changes behind is disconnected.
- **A change that changes nothing is not told**, unlike in vanilla.
- **Names.** A player is found by `id`, else by `name`: among the players online, then in the lists, then, in offline mode, from the name. Mojang is not asked, so an entry that none of these know is left out.
- **Operator levels** are 0 to 4, as in vanilla, and `ops.json` loads with level 0.

## Consequences

`bypassesPlayerLimit` lets a player into a full instance. The lists are copied for each change while a client listens.
