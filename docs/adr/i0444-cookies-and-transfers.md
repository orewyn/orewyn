# i0444. Cookies are asked for at login, by the names in the manifests

Status: accepted

## Context

A plugin sends a player to another instance and wants to know there where the player came from. The client keeps cookies through a transfer and gives one back only when asked, by name. The login event is a decide event: a handler cannot ask and wait for an answer.

## Decision

- A manifest lists the cookies that its plugin reads (`cookies`, at most 8, only with a subscription to `orewyn:player/login`). The kernel gives the edge the names of the plugins that are on, again after a reload. The edge asks for each name before it raises the login event, which carries the answers.
- `host:clients/manage` gets `store-cookie` and `transfer`. There is no `transfer` in configuration and no cookie request in play: nothing needs one yet. A switch behind a proxy has since needed one ([ADR i0719](i0719-plugins-move-players.md)).
- The host signs nothing. A plugin signs what it must trust, because only it knows which instances share a key.
- The `transfer` command is vanilla's, at level 3.

## Consequences

A login costs one round trip for each name. Every plugin that reads the login event sees every cookie that any plugin asked for, so a cookie is no place for a secret. A plugin that wants a cookie at another moment needs a new event.
