# ADR-2649: A path query can walk on lava

Status: accepted
Date: 2026-12-29

## Context

A provider of mobs can move a strider ([ADR-2595](ADR-2595-a-provider-can-run-striders.md)), but no path led it over lava ([orewyn#2649](https://github.com/orewyn/orewyn/issues/2649)). The costs of a query could already open lava, but a mob that floats in it is not on the ground and its path did not start at the surface.

## Decision

`PathQuery` has the flag `can_walk_on_lava`. With it, lava costs nothing unless the query's costs say otherwise, a mob whose feet are in lava can be searched for, and its path starts at the surface of that lava, as vanilla's does for a mob that stands on the fluid. The other costs of a strider stay with the plugin.

## Consequences

The paths are vanilla's walking paths, so none leads from a lake two or more blocks deep up onto a shore level with its surface. No recording compares them with vanilla's strider yet. The flag is one more bit of the query's flags, so a plugin built before it asks as before.
