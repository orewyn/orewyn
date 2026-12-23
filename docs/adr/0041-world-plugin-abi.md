# 0041. The plugin entry point for scopes, and the host contracts

Status: accepted

## Context

A copy needs its scope context once, its world events, and its bus messages. Plugins need to read and change worlds and to send system messages.

## Decision

- `orewyn:plugin` is version 0.3.0. `entry` gains `start(context)`, called once for each copy after `init` (and again for a copy that replaces a trapped one). `scope-context` holds the scope (`instance` or `world`), the world ID and the world handle. `tick-input` gains `events` (the world events that the plugin subscribes to, for the worlds it sees) and `messages` (the bus messages). The prompt names `receive` as a separate export; see ADR 0038.
- New host contracts, which the host answers itself and which need a permission that the admin approves: `host:worlds/read` (all, lookup, id, kind, spawn, player-count, world-of), `host:worlds/manage` (create, unload, move-player), `host:players/message` (send) and `host:bus/send` (send). Each call knows its copy, so the bus can tag the source world. Lists and the spawn point are strings, because contract functions use a small type set (ADR 0033). The WIT parameter `target` stands for a world, because `world` is a WIT keyword.
- Changes that plugins ask for (create, unload, move, message) are queued and applied once at the end of a tick, after the plugin calls and before the edge is answered. A move that a plugin asks for in tick N shows in the client after tick N. `move-player` accepts a world that was created in the same tick, because changes apply in the order asked.
- Two events, `orewyn:world/player-entered` and `orewyn:world/player-left`, have no fields to set. A move raises `left` in the old world and `entered` in the new one, in that order, for the next tick's calls.
- Components that a world-scope plugin defines are defined at start, like those of an instance-scope plugin.

## Consequences

Every guest implements `start`. A plugin that imports a host contract must ask for its permission in the manifest, as for the log.
