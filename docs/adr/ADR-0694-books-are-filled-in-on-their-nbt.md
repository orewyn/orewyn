# ADR-0694. A written book is filled in on its NBT, and keeps what it cannot fill

## Context

A written book can hold `selector`, `score` and `nbt` components, which vanilla fills in for the first reader. The instance's text model holds none of them, and the instance has no NBT paths and no scoreboard objectives.

## Decision

- The pages are filled in on their NBT, so that every key the instance does not fill in stays.
- Selectors become the names they find. A score becomes empty, as vanilla's does for an objective that does not exist.
- An `nbt` component stays as written, and its book is not marked as resolved.

## Consequences

- A book with an `nbt` component is filled in again at each reading, until the instance fills them in.
- Names are those of the first reading, as in vanilla.
