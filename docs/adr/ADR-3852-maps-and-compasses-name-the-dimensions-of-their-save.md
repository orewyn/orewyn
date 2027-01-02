# ADR-3852. Maps and compasses name the dimensions of their save

## Context

A map and the lodestone target of a compass name a dimension. Vanilla writes `minecraft:overworld` there. In memory Orewyn compares both with world IDs, and the client knows a world by its ID.

## Decision

- The names follow [ADR-3761](ADR-3761-a-player-file-names-the-dimensions-of-its-save.md): on disk a world of the save has its dimension name, in memory its world ID.
- `maps/<id>.dat` of the default world's save is translated as it is read and written.
- A lodestone target is translated in player files and in the chunks and entity files of a save, however deep the compass is carried. Chunks take the worlds of the save from the worlds that the storage has open on that folder.

## Consequences

- A lodestone target in a world of another save keeps its world ID, which vanilla does not know.
- A compass in data that a plugin keeps as its own bytes is not translated.
- A chunk that is loaded while a world of its save is not open keeps that world's dimension name.
