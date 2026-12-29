# ADR-2615. Plugins add registry entries as data that is read at the start

## Context

A client gets registries such as enchantments, damage types and biomes only in the configuration state, and numbers their entries by position. It disconnects on an entry that it cannot read and on a reference to one that it does not have. Without entries of their own, plugins can only imitate them with custom item data and resource packs, and data packs add none either ([ADR-0708](ADR-0708-data-packs-give-what-vanilla-reloads.md)).

## Decision

- A plugin may add entries to `banner_pattern`, `damage_type`, `enchantment`, `instrument`, `jukebox_song`, `painting_variant`, `trim_material`, `trim_pattern` and `worldgen/biome`. Any other registry is refused, and joins the list only together with its check.
- The entries are data in the package: JSON files in the form and at the paths of a data pack, in a custom section beside the manifest ([ADR-0024](ADR-0024-manifest-in-a-custom-section.md)). No contract adds an entry, so the host knows them before it runs any code. A native plugin passes the same files.
- The package may also hold tag files of these registries. They add to a tag and never replace one.
- An entry is in the namespace of its plugin's ID. Two plugins that add the same entry are a conflict that is refused when plugins load, as with commands.
- The manifest asks for the permission `host:registry/write`, because a bad entry can keep every client out.
- The data packs of an instance add entries to the same registries, through the same loader and the same checks. This replaces that limit of ADR-0708. Vanilla's own entries are not replaced or removed, by a pack or by a plugin.
- The added entries come after vanilla's, sorted by ID, so vanilla's keep their numbers. Vanilla's entries are still sent without data, and the added ones with it.
- Every entry is untrusted and is checked as strictly as the client reads it, with the entries, tags and items that it names. A plugin with an entry that fails is not loaded. A pack's entry that fails is named in the log and left out.
- The section is at most 1 MiB and holds at most 1024 entries. The entries of one registry are at most 1 MiB together, as they are sent.
- The set is fixed from the start to the stop of the instance. A reload that adds, changes or removes an entry or one of these tags is refused as a whole, and the log says that it needs a restart. A plugin that is turned off while the instance runs leaves its entries until the next start.
- A game instance sends the added entries, with their data, to its proxies on the link, as it sends its tags ([ADR-0826](ADR-0826-a-game-instance-sends-its-tags-to-the-proxy.md)). This takes a new link version ([ADR-0498](ADR-0498-the-link-speaks-back-to-the-last-release.md)). A game instance with added entries refuses a link that lacks it.
- The core's engines read an added entry as they read vanilla's: a fight runs the enchantment effects and damage type values that it knows. The load names the effects that the core does not run, and a plugin gives them their behaviour through events. A biome is what the client shows and what rules ask about; its features, carvers and spawns are for the plugin that generates or spawns.

## Consequences

- A new or changed entry needs a restart. Code changes still reload.
- Each game instance can have its own entries, because a player who moves between instances goes through configuration ([ADR-0294](ADR-0294-switching-instances.md)).
- Saved data names entries by ID. When a plugin is gone, a chunk with its biome fails to load and names the biome, so nothing overwrites it. An item keeps the missing enchantment in its saved form, and clients are not shown it.
- A game version that changes the form of an entry needs a new check, and may need new files from the plugin.
- Dimension types, dialogs, chat types and mob variants cannot be added this way.
