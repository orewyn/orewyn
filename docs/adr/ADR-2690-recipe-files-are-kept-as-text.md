# ADR-2690. Recipe files are kept as text

## Context

The instance keeps every recipe file, because an edit of a plugin and a reload build the recipes again. As a tree of JSON values the files take about ten times the memory of their text.

## Decision

The content of the data packs keeps each recipe file as the text that it was read from. Whoever builds from a recipe reads the text as JSON again. A file is checked to be JSON once, when it is read.

## Consequences

Each build of the recipes and of the smelting recipes of loot parses the files again. `memory_cost` holds the budget of the kept files.
