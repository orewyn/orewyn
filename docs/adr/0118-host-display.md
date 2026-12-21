# 0118. The host contract `host:display` and the text wire form

Status: accepted

## Context

The SDK helper library `loam-kit` builds menus, scoreboards and announcements on calls that show a player styled text outside chat ([milestone 0.0.11](../milestones/0.0.11.md)). `host:players/message` takes a plain string, and host contract values have no records.

## Decision

- A new host contract package `host:display@0.1.0`, interface `write`, with the permission `host:display/write`: `message` (a styled system message), `action-bar`, `title` (title, subtitle and the fade in, stay and fade out ticks) and `clear-title`. The `world-plugin` world imports it. Later slices of 0.0.11 add boss bars, the sidebar, teams and particles to this interface.
- Styled text crosses the contract as bytes in the text wire form: for each span its style bits, the colour's length (one byte, 0 for none) and bytes, then the text's length (four bytes, little-endian) and bytes. The SDK writes it from its `Text`; `loam_model::Text::from_wire` reads it. The edge sends it as a text component, with `extra` for several spans.
- Calls are queued like every other host request and applied after the plugin calls of a tick, in the order asked. They change no state of the kernel.
- Boss bars (`boss-bar`, `remove-boss-bar`): each plugin numbers its own bars, and the host makes the client's bar ID from the plugin ID's hash and the number, so two plugins never share a bar. The edge remembers which bars the client shows, so the first call adds a bar and later calls change its name, progress and style. `ponytail:` a bar stays when its plugin unloads, until the player leaves. Upgrade path: the kernel removes a plugin's bars when it unloads the plugin.
- The sidebar (`sidebar`, `clear-sidebar`): a title and at most 15 lines, top first, sent as one objective, `loam_sidebar`, in the sidebar slot, with one score a line, the line's text as the score's display name and no number. The lines cross the contract as one byte list: each line's length (four bytes, little-endian) and its text. The edge remembers how many lines the client shows: a shorter list resets the lines that are gone. `ponytail:` the client has one sidebar, so the last call wins whichever plugin made it, and the sidebar stays when its plugin unloads. Upgrade path: the kernel keeps a sidebar for each plugin and shows the one with the highest priority, and removes a plugin's sidebar when it unloads it.
- Teams (`team`, `remove-team`): a team on one player's client, with a prefix, a suffix, one of the 16 chat colours and its members by name. Each plugin names its own teams: the client's team name is the plugin ID's hash, in eight hex digits, then `_` and the name, so two plugins never share a team. The first call adds the team; later calls change its settings and send the members who left and joined. `ponytail:` teams stay when their plugin unloads, until the player leaves; name tag visibility, collision and friendly fire keep vanilla's defaults. Upgrade path: the kernel removes a plugin's teams when it unloads it, and a later version of `team` takes those options.
- Particles (`particle`): a vanilla particle that takes no options, by name (`minecraft:` may come first), a centre and a spread on each axis as text (`x y z dx dy dz`), and a count of at most 1000, for one player. The edge maps the name with `Particle::from_name`, which the codegen now writes for every tagged union, from the variant names of the schema. `ponytail:` the host does not know the particle names, so a name that is unknown or takes options is dropped by the edge with a warning, not refused; the speed is 0; there is no call for all players nearby. Upgrade path: the kernel reads the particle registry and the host refuses such a name; a later version of `particle` takes the speed and the options (dust colour, block state); a `particle-near` call sends to the players within view distance.
- `host:players/message` stays as it is, so plugins built for it keep working; its system messages now go through the same text component code.

## Consequences

Plugins show styled text without a dependency on JSON. The wire form is a contract: a change needs a new version of `host:display`. When contract values gain records, a record can replace the bytes without changing the SDK's API.
