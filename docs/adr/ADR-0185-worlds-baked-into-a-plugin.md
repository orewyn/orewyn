# ADR-0185. A plugin ships its map as code

## Context

A minigame plugin ships its own map, and a world folder copied beside the package is a second thing to install that can go stale. A schematic or world file in the package cannot be reviewed in a diff and needs a world editor to make.

## Decision

A baked map is code: the plugin's `orewyn:world-gen/api` generator sets the blocks of each chunk through `orewyn::baked::generate`.

## Consequences

A baked world is the same on every run and seed. The generator has a deadline, so this suits small maps, not terrain. Block entities and entities cannot be baked.
