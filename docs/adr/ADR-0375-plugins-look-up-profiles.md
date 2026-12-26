# ADR-0375. Plugins look up profiles beside the tick

## Context

A plugin that gives an NPC or a head the skin of a player has no network.

## Decision

- The host import `host:profiles/lookup` (permission `host:profiles/read`) asks by name or UUID. It returns a ticket, and the answer arrives in a later tick as a message. It is recorded as the input `profiled`, so a replay asks nobody.
- The lookup shares the session client and the user cache of [ADR-0329](ADR-0329-offline-players-by-name.md), and uses the `getProfileById` endpoint of the discovery document for the signed textures.
- It works in offline mode too, because the plugin asks for a Mojang account. Offline mode reads and writes no user cache file.
- Full profiles are kept for ten minutes and unknown names for one, in memory, at most 1000. A failure is not kept. A plugin has at most 8 lookups open.
- The skin of a player who is online is no lookup: it is the `skin` of the client information.

## Consequences

An instance with such a plugin reaches Mojang's services also in offline mode. A changed skin shows after at most ten minutes. Lookups of different plugins for one unkept name are separate requests.
