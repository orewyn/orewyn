# ADR-0341. Plugins offer resource packs through a contract of their own

## Context

A minigame needs packs for one player or world, offered and removed during play. The client downloads a pack from whatever host the offer names, so an offer tells that host the player's address.

## Decision

- `host:resource-packs/write` has `offer` and `remove`. It is not part of `host:display/write`: a plugin that may show titles must not thereby send players to another host.
- A URL is `https` and comes with the SHA-1 of the file, as for the config's pack ([ADR-0305](ADR-0305-the-resource-pack-of-an-instance.md)). The instance never downloads it.
- A plugin numbers its packs from 0 to 15. The UUID on the wire is derived from the plugin's ID and the number, so two plugins cannot replace or remove each other's packs, or the config's.
- The client's status raises `orewyn:player/resource-pack`, only for a pack that the edge sent to it. A player who declines a required pack is disconnected.
- A plugin that is disabled or removed takes its packs off every client, and a client that leaves the instance drops them first.

## Consequences

What a client says about a pack is its own word: `loaded` does not prove that a player sees it. `ponytail:` there is no offer to everyone, and an offer does not outlive an instance switch, so a plugin offers on each join; the upgrade path is a set for everyone in the kernel ([ADR-0381](ADR-0381-plugins-set-server-links.md)).
