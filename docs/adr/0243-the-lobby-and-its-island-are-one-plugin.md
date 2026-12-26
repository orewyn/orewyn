# 0243. The lobby and its island are one plugin

Status: accepted. Date: 2026-12-23.

## Context

The example lobby is a steampunk island that shows off `orewyn::kit`. No plugin can place blocks in a running world yet (breaking and placing milestone), so the island comes from a world generator. The generator was first a second package, `plugins/example/skyport`, so that the code on chunk workers held no permission to message or move players. An admin then had to install two packages, and the owner asked for one plugin.

## Decision

- One package, `plugins/example/lobby`, holds the island and the game logic. It is built by `cargo orewyn build`, which makes the bindings of the engine contract.
- `example:lobby` is both the generator and the extension that plays on the island, so a world sets `generator = "example:lobby"`. The host gives the generator a copy of its own ([0351](0351-a-generator-at-world-scope-has-its-own-copy.md)).
- `example:matches` stays a second ID in the package, because it runs at instance scope.
- A lobby world without the island gets one message for each player and a warning in the log, which name the missing `generator` line.
- The match maker takes players who right-click the lamp at the dock, not every two players who join, which would take them off the island as they arrive.
- The market stall is a Sponge schematic, to show `kit::schematic`; any export of a world editor can replace it.
- The generator draws one chunk at a time: each builder draws the whole island and the model keeps what falls in the chunk, and a builder that cannot reach the chunk is skipped. A call has 20 ms before the host stops it, which one build of the whole island passes.

## Consequences

An admin installs one file. Every plugin of one component must request every host import of the component, so the generator holds the lobby's permissions too. The match worlds stay empty void worlds unless `example:matches` names a template.
