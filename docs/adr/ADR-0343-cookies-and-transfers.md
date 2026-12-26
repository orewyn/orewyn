# ADR-0343. Cookies are asked for at login, by the names in the manifests

## Context

A plugin that sends a player to another instance wants to know there where the player came from. The client gives a cookie back only when asked by name, and a handler of the login decide event cannot ask and wait.

## Decision

- A manifest lists the cookies that its plugin reads (`cookies`, at most 8, only with a subscription to `orewyn:player/login`). The kernel gives the edge the names of the plugins that are on, again after a reload. The edge asks for each name before it raises the login event, which carries the answers. A switch between instances asks in play ([ADR-0415](ADR-0415-plugins-move-players.md)).
- `host:clients/manage` has `store-cookie` and `transfer`. There is no `transfer` in configuration.
- The host signs nothing. A plugin signs what it must trust, because only it knows which instances share a key.
- The `transfer` command is vanilla's, at level 3.

## Consequences

A login costs one round trip for each name. Every plugin that reads the login event sees every cookie that any plugin asked for, so a cookie is no place for a secret.
