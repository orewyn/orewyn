# ADR-0034. Read and change worlds through host contracts

## Context

Plugins need to read and change worlds and to send system messages.

## Decision

- `entry` has `start`, called for each copy after `init`.
- The host answers these contracts itself, each under a permission that the admin approves: `host:worlds/read`, `host:worlds/manage` and `host:players/message`.
- Changes that plugins ask for (create, unload, move, message) are queued and applied at the end of the tick, in the order asked, so a move may target a world created in the same tick.
- The events `orewyn:world/player-entered` and `orewyn:world/player-left` have no fields to set. A move raises `left` in the old world and then `entered` in the new one.

## Consequences

A plugin that imports a host contract must ask for its permission in the manifest.
