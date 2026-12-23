# 0265. Worlds baked into a plugin

Status: accepted

## Context

A minigame plugin ships its own map. The host gives a plugin no files, and copying a world folder next to the package is a second thing to install that can go stale.

## Decision

The map is code: an `orewyn_kit::blueprint::Blueprint`, an ordered list of filled boxes, which `orewyn::baked` in the SDK stamps into each chunk for the plugin's `orewyn:world-gen/api` generator. The blueprint is pure data in the kit, so layouts are unit tested as plain Rust; only the stamping knows the chunk model.

Rejected: a schematic or a Slime or Polar file inside the package. A binary map cannot be reviewed in a diff and needs a world editor to make; `orewyn::kit::schematic` stays for plugins that have one.

## Consequences

A baked world is the same on every run and seed, and one file installs the plugin and its map. A WebAssembly generator has one copy and a deadline, so this suits small maps, not terrain. Block entities and entities cannot be baked until a chunk from a plugin can carry them usefully.
