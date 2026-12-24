# i0439. Plugins play sounds by name

Status: accepted

## Context

Nearly every minigame plays sounds. A plugin wants vanilla sounds and the sounds of its resource pack, to one player, from a place or from an entity, and wants to stop them. The instance does not know the sounds of a resource pack.

## Decision

`host:display/write` gets `sound`, `player-sound`, `npc-sound` and `stop-sound`.

- A sound is sent by name, inline, as vanilla's `/playsound` sends it. The host checks the form of the name (at most 256 bytes), not that the sound exists. No fixed range is set.
- Volume and pitch cross the contract in thousandths, as boss bar progress does. Volume is at most 1000 and pitch at most 2; a value over that is refused.
- A plugin copy plays or stops at most 32 sounds a tick for one player. The next call is refused.
- A sound follows only a player or an NPC of the plugin in the listener's world. When the listener's client does not show that entity, nothing plays.

## Consequences

A resource pack adds sounds without any registry in the instance. A misspelt name is silent on the client and not refused. Sounds from other entities wait until plugins can name them. An NPC spawned in the same tick is not on the client yet, so it cannot be heard in that tick. The limit counts for each copy of a plugin, so a plugin with a copy for each region has one budget in each.
