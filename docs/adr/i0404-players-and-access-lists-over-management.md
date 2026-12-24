# i0404. Players and access lists over the management protocol

Status: accepted

## Context

A management client reads and changes the whitelist, operators, bans and IP bans, lists and kicks players, and is told of each change, however it was made ([ADR 0697](0697-the-management-protocol.md)). Behaviour was read from the classes of the vanilla server 26.4.1.

## Decision

- **One store.** Each call changes a list of the access store ([ADR 0205](0205-the-access-lists.md)) under one lock, so a login never sees half of a `/set` or `/clear`. It runs in a tick, as a recorded input.
- **Notices come from the store.** It compares the lists before and after each change and sends what differs, so a command, RCON and a client are told alike. The kernel sends joins and leaves through the same channel. The comparison is skipped when no client listens. A client that falls 1024 changes behind is disconnected.
- **A change that changes nothing is not told.** Vanilla tells an entry again that is added again.
- **Names.** A player is found by `id`, else by `name`: among the players online, then in the lists, then, in offline mode, from the name. Mojang is not asked, so an entry that none of these know is left out ([#426](https://github.com/orewyn/orewyn/issues/426)).
- **Operator level 0.** Vanilla allows 0 to 4, so `ops.json` now loads with level 0 too.

## Consequences

`bypassesPlayerLimit` is kept and does not yet let a player into a full instance ([#425](https://github.com/orewyn/orewyn/issues/425)). Comparing copies the lists for each change while a client listens.
