# ADR-0303. A rolling upgrade goes service, game instances, proxies

## Context

A stopping game instance hands its players over, which needs the service instance: the instance that takes a player claims them from it.

## Decision

A cluster upgrades the service instance first, then its game instances, then its proxies, one instance at a time. The service goes first and alone, so that no game instance stops while nobody can take its players. No command drives it: an operator or a service manager restarts each instance.

## Consequences

A release with another Minecraft protocol version needs the whole cluster stopped.
