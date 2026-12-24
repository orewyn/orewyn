# i0442. Resource packs of plugins

Status: accepted

## Context

The config offers one pack to the whole instance, before play ([ADR i0289](i0289-the-resource-pack-of-an-instance.md)). A minigame needs packs for one player or world, offered and removed while playing ([issue 442](https://github.com/orewyn/orewyn/issues/442)). The client downloads a pack from whatever host the offer names, so an offer tells that host the player's address.

## Decision

- A contract of its own, `host:resource-packs/write`, with `offer` and `remove`. It is not part of `host:display/write`: a plugin that may show titles must not thereby send players to another host.
- A URL is `https` and comes with the SHA-1 of the file, as for the config's pack. The instance never downloads it.
- A plugin numbers its packs from 0 to 15. The UUID on the wire is derived from the plugin's ID and the number, so two plugins cannot replace or remove each other's packs, or the config's.
- The client's status raises `orewyn:player/resource-pack`, only for a pack that the edge sent to it. A player who declines a required pack is disconnected, as for the config's pack.
- A plugin that is disabled or removed takes its packs off every client, and a client that leaves the instance drops them first.

## Consequences

- A plugin asks for one more permission.
- What a client says about a pack is its own word: `loaded` does not prove that a player sees the pack.
- `ponytail:` there is no offer to everyone, and an offer does not outlive an instance switch; a plugin offers on each join. Upgrade path: a set for everyone in the kernel, as the pause menu links have ([ADR i0539](i0539-plugins-set-server-links.md)).
