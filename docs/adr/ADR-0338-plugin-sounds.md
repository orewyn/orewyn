# ADR-0338. Plugins play sounds by name

## Context

Plugins want vanilla sounds and the sounds of their resource pack, which the instance does not know.

## Decision

`host:display/write` has `sound`, `player-sound`, `npc-sound` and `stop-sound`.

- A sound is sent by name, inline, as vanilla's `/playsound` sends it. The host checks the form of the name (at most 256 bytes), not that the sound exists. No fixed range is set.
- Volume and pitch cross the contract in thousandths. Volume is at most 1000 and pitch at most 2; a value over that is refused.
- A plugin plays or stops at most 32 sounds a tick for one player. The next call is refused.
- A sound follows only a player or an NPC of the plugin in the listener's world. When the listener's client does not show that entity, nothing plays.

## Consequences

A misspelt name is silent on the client and not refused. An NPC spawned in the same tick cannot be heard in that tick.
