# 0352. The lobby island is a shell computed by column

Status: accepted. Date: 2026-12-23.

## Context

The owner asked for a lobby island that feels like a real island world, with mountains in layers. A generator call has 20 ms before the host stops it, and solid mountain columns of up to 100 blocks passed the 5 ms soft deadline and then, on a busy machine, the hard one. The references were open-source worlds: the palettes and biome layers of [TerraOverworldConfig](https://github.com/PolyhedralDev/TerraOverworldConfig) (CC-BY-4.0) and the terraced cliffs of [Veloren's world generator](https://book.veloren.net/internals/worldgen/worldgen.html). Only the ideas are used; no code or data is copied.

## Decision

`plugins/example/lobby` computes the land column by column from integer noise: an outline of overlapping ellipses, peaks cut into terraces, rock bands at fixed heights, and water, trees and a path laid on top. A column holds only the blocks that open air can see; the inside is empty. An integration test walks from the plaza to the summit.

## Consequences

A chunk builds well inside the soft deadline. A lobby that let players dig would show the empty inside and would have to fill it. A change to the terrain can break the path, which the walk test reports.
