# i0281. A rolling upgrade goes service, game instances, proxies

Status: accepted

## Context

A game instance [drains](i1220-a-stopping-instance-drains.md) when it stops and a proxy [transfers its players](i1227-a-stopping-proxy-transfers-its-players.md), but a drain needs the service instance: the instance that takes a player claims them from it.

## Decision

- **A cluster upgrades the service instance first, then its game instances, then its proxies,** one instance at a time. The service goes first and alone, so that no game instance stops while nobody can take its players. No new command drives it: an operator or a service manager restarts each instance.
- **A test upgrades a whole cluster with players in it.** It has no build of the release before, so an instance of that release is this build speaking the link version before this one (`Member::link_version`, which no config key sets). Since [ADR i1254](i1254-the-link-speaks-back-to-the-last-release.md) it speaks the oldest version that this build still speaks, `OLDEST`. Each link of a half upgraded cluster then agrees on that version and leaves out what came after it. It does not test a message encoding that this build no longer has.

## Consequences

- The gate of the newest link version, the drain, is exercised by a whole cluster.
- A release with another Minecraft protocol version needs the whole cluster stopped.
