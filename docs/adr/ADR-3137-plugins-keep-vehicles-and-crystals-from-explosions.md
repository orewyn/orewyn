# ADR-3137. Plugins keep boats, minecarts and end crystals from explosions

## Context

Plugins keep frames and paintings from an explosion ([ADR-3136](ADR-3136-plugins-keep-hanging-entities-that-no-player-breaks.md)), but an explosion still breaks a boat, a minecart or an end crystal. A shot at one already raises `orewyn:world/projectile-hit`.

## Decision

`orewyn:world/break-entity` also asks about a boat, a minecart and an end crystal that an explosion reaches, with `cause` `explosion` and `loss` `all`. It is held back as the other acts are ([ADR-0581](ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)).

- It asks for each harm, not only for the one that breaks. A TNT minecart lights at the first touch, and whether damage breaks a vehicle is known only when it is applied.
- It asks whoever caused the explosion. A new field, `player`, holds the online player who did, because no player event covers these. For a frame or a painting it is always empty.
- A cancel keeps the entity from the harm. The push of the explosion is no harm: it moves a boat or a minecart at once.
- The harm is applied only if the entity is still there.

## Consequences

- While a plugin watches the event, the harm lands one tick later than in vanilla.
- An explosion asks once for each vehicle and crystal that it reaches. A plugin that watches for frames is asked about these too.
- A minecart has no UUID in `target`, so a plugin tells it by its position.
