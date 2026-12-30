# ADR-3215. A proxy plugin can move a player with no loading screen

## Context

A vanilla client shows a loading screen for three packets only: `start_configuration`, `login` and `respawn`. A move between two instances that hold the same world needs none of them, and [ADR-0294](ADR-0294-switching-instances.md) sends the first two on every move.

## Decision

- **The screen stays the default.** A proxy raises `orewyn:player/switch` for a move between two game instances, after the new one accepted the player. This adds to the one host event of [ADR-0295](ADR-0295-plugins-on-a-proxy.md).
- **Two vetoes.** A cancel of `loading-screen` keeps the client in play. The screen still shows when the client lacks registry data of the new instance, or when the player lands in a world of another dimension type. A cancel of `checks` too skips the screen whatever differs, and the plugin answers for what the client makes of it.
- **The event says `same-registries`**, so a plugin knows what it asks for.
- **In play, the proxy does what configuration would.** It takes away what the old instance showed (entities, tab list, scoreboard, boss bars, titles, menus, dialogs, effects, camera), sends the tags of the new instance and keeps the entity ID, the chat session and the chunks.
- **The player is not pulled back.** A position within 3 blocks of where the client is becomes a teleport by nothing. A position further off keeps the client's velocity.
- **A world of another name and the same dimension type** replaces the chunks and keeps the level, so sky and height stay.
- A plugin that fails or times out leaves the screen.

## Consequences

- External instances ([ADR-0298](ADR-0298-switching-to-external-instances.md)) always show the screen: the client is configured again.
- Differing registry data shows the screen unless the plugin cancels `checks`. The client then keeps its own entries, and an ID that it does not know can end the connection.
- A plugin that cancels `checks` for a world of another height can get chunks that the client cannot read.
- The client keeps the server brand, features and resource packs of the first instance.
- The seamless path relies on how the 26.4.1 client handles these packets, which a new release can change.
