# ADR-3631. Shots and blasts take shulker bullets down, and bullets are saved

## Context

[ADR-2876](ADR-2876-plugins-shoot-shulker-bullets.md) let arrows, thrown things and explosions pass a bullet by, and did not save a bullet. Vanilla does neither ([#3631](https://github.com/orewyn/orewyn/issues/3631)).

## Decision

- What a shot can meet includes bullets. The shot hits as it hits anything, and the bullet is gone with its hurt sound and particles. A cancelled `projectile-hit` leaves the bullet.
- An explosion takes away each bullet within twice its radius, behind cover too. A gust of wind does not.
- A bullet is saved with its chunk in vanilla's fields: `Target`, `Dir`, `Steps`, `TXD`, `TYD` and `TZD`.

## Consequences

- As in vanilla, a bullet drops a target that is not there at its first tick after a load, and falls.
- A bullet whose own hit waits for the plugins cannot be taken down.
- Only a bullet that a mob shot does this: one that `/summon` makes stays a still entity.
