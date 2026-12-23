# 0243. The lobby and its island are one plugin

Status: accepted. Date: 2026-12-23.

## Context

The example lobby is a steampunk island that shows off `loam::kit`. No plugin can place blocks in a running world yet (0.2.1), so the island comes from a world generator. The generator was first a second package, `plugins/example/skyport`, so that the code on chunk workers held no permission to message or move players. An admin then had to install two packages, and the owner asked for one plugin.

## Decision

- One package, `plugins/example/lobby`, holds the island and the game logic. It is built by `cargo loam build`, which makes the bindings of the engine contract.
- Inside it the generator keeps its own ID, `example:lobby-island`. It is not a child (`example:lobby/island`), because a child takes the parent's `scope = "world"`. One ID for both does not work: a world asks its generator while it loads, before a world-scope copy exists, so the start fails with "unavailable in this world"; and one copy would make the lobby's tick and chunk generation wait for each other.
- `example:matches` stays a third ID in the package, because it runs at instance scope.
- A lobby world without the island gets one message for each player and a warning in the log, which name the missing `generator` line.
- The match maker takes players who right-click the lamp at the dock, not every two players who join, which would take them off the island as they arrive.
- The market stall is a Sponge schematic, to show `kit::schematic`; any export of a world editor can replace it.
- The generator draws one chunk at a time: each builder draws the whole island and the model keeps what falls in the chunk, and a builder that cannot reach the chunk is skipped. A call has 20 ms before the host stops it, which one build of the whole island passes.

## Consequences

An admin installs one file. Every plugin of one component must request every host import of the component, so the generator holds the lobby's permissions too. The match worlds stay empty void worlds unless `example:matches` names a template.
