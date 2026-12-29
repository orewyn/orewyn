# ADR-3139. With `vanilla:portals` off, a travel is announced and not done

## Context

A plugin that runs portal travel itself could only cancel the travel that Orewyn would do. Its `react` handler was then not called, so it never saw a cancel or a `set_target` of another plugin ([ADR-0244](ADR-0244-plugins-decide-portal-travel.md)).

## Decision

- With `vanilla:portals` off, `orewyn:player/portal` still starts `to` as the linked world.
- The kernel then moves no player and builds nothing for a travel, whatever the plugins settle on. A travel that nothing cancels or refuses still reaches `react` with the settled `to`.
- What else follows a link stays as it was with the part off: a death in a Nether or an End respawns in the same world, and `/execute in` takes no linked world first.

## Consequences

- A plugin that turns the part off runs the whole travel, and sees the decisions of other plugins.
- The checks on `to` stay: a world that does not exist, or a Nether that the game rules bar, refuses the travel, and a barred linked world raises no event.
