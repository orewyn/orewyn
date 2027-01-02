# ADR-3748. The management protocol names worlds in `orewyn:` methods

## Context

Vanilla's protocol names no world, so `minecraft:gamerules` reaches the default world's save only ([ADR-0317](ADR-0317-change-settings-and-rules-while-running.md)). A panel must manage worlds that keep rules of their own.

## Decision

- **Worlds.** `orewyn:worlds` lists the loaded worlds. `orewyn:worlds/gamerules` and `/update` take a world ID and act as vanilla's methods do on that world. A world that is not loaded is refused.
- **Shared saves.** A change reaches every world that shares the save, as a command does. `orewyn:notification/worlds/gamerules/updated` names the loaded ones in one message.
- **Vanilla.** `minecraft:gamerules` and its notification keep meaning the default world. A change there sends both notifications.

## Consequences

A client that listens to both notifications hears a change of the default world twice. The weather is what players see, so it fades after a change.
