# 0217. The lobby island is its own generator package

Status: accepted. Date: 2026-12-22.

## Context

The example lobby became a steampunk island that shows off `loam::kit`. No plugin can place blocks in a running world yet (0.2.1), so the island has to come from a world generator. A generator implements the engine contract `loam:world-gen/api`, and every plugin of one component must request every host import of that component.

## Decision

- The generator is its own package, `plugins/example/skyport`, built by `cargo loam build`. It asks for `host:blocks/read` only.
- `plugins/example/lobby` keeps the game logic and reads the island's places from the generator's `layout.rs`, so the two cannot disagree.
- The match maker takes players who right-click the lamp at the dock, not every two players who join, which would take them off the island as they arrive.
- The airship's gondola is a Sponge schematic, to show `kit::schematic`; any export of a world editor can replace it.

## Consequences

An admin installs two packages. The generator, which runs on chunk workers, holds no permission to message, move or show anything to players. The match worlds stay empty void worlds until the lobby uses templates (0.1.3).
