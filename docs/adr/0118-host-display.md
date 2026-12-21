# 0118. The host contract `host:display` and the text wire form

Status: accepted

## Context

The SDK helper library `loam-kit` builds menus, scoreboards and announcements on calls that show a player styled text outside chat ([milestone 0.0.11](../milestones/0.0.11.md)). `host:players/message` takes a plain string, and host contract values have no records.

## Decision

- A new host contract package `host:display@0.1.0`, interface `write`, with the permission `host:display/write`: `message` (a styled system message), `action-bar`, `title` (title, subtitle and the fade in, stay and fade out ticks) and `clear-title`. The `world-plugin` world imports it. Later slices of 0.0.11 add boss bars, the sidebar, teams and particles to this interface.
- Styled text crosses the contract as bytes in the text wire form: for each span its style bits, the colour's length (one byte, 0 for none) and bytes, then the text's length (four bytes, little-endian) and bytes. The SDK writes it from its `Text`; `loam_model::Text::from_wire` reads it. The edge sends it as a text component, with `extra` for several spans.
- Calls are queued like every other host request and applied after the plugin calls of a tick, in the order asked. They change no state of the kernel.
- Boss bars (`boss-bar`, `remove-boss-bar`): each plugin numbers its own bars, and the host makes the client's bar ID from the plugin ID's hash and the number, so two plugins never share a bar. The edge remembers which bars the client shows, so the first call adds a bar and later calls change its name, progress and style. `ponytail:` a bar stays when its plugin unloads, until the player leaves. Upgrade path: the kernel removes a plugin's bars when it unloads the plugin.
- `host:players/message` stays as it is, so plugins built for it keep working; its system messages now go through the same text component code.

## Consequences

Plugins show styled text without a dependency on JSON. The wire form is a contract: a change needs a new version of `host:display`. When contract values gain records, a record can replace the bytes without changing the SDK's API.
