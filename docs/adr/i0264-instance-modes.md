# i0264. One binary, three instance modes

Status: accepted

## Context

A cluster has proxy instances, which hold the player connections, and game instances, which run worlds and plugins ([architecture](../design/architecture.md)). The [link](0193-the-link-crate.md) and the [certificates](0164-cluster-certificates.md) exist, but every instance ran alone.

## Decision

- The key `mode` is `standalone` (the default), `proxy` or `game`. One binary, `orewyn`, runs all three, so an admin installs one file.
- A proxy dials the game instances of `cluster.games`, and dials again when a link ends. A game instance listens on `cluster.listen`, on loopback by default, and gives a link to proxies of its cluster only. One side dials, so a game instance needs no list of proxies, and a proxy can be added without a change to any game instance.
- A game instance binds no game port. A proxy starts no kernel, plugin or world.
- A listener that a mode does not open is refused in the config, not ignored.
- Until the internal protocol carries messages, any message on a link ends it.

## Consequences

- The internal protocol has a link to put its messages on, and both ends already refuse peers of the wrong role.
- A game instance does not run the Java protocol, but the binary still holds its code. A build without it needs the code that storage and the instance share with the protocol module to move out first; that is its own work.
