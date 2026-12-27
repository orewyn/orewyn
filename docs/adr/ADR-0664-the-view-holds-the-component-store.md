# ADR-0664. The view holds the component store

## Context

A call that runs beside the tick packs its query rows while the tick changes the store. [ADR-0578](ADR-0578-plugins-read-a-published-view.md) leaves components and the progress of players out of the view.

## Decision

- The view holds the component store: the array of each component, the entities and the layout version. Each array is behind `Arc`, so publishing copies one pointer for each array, and the first change after a publication copies that array alone.
- Query rows and handle lists are packed from the view. Publishing gives every entity of the view its handle, and packing issues none.
- Write columns are checked against the live store when they apply. They name the rows that the call was packed with, and a row whose entity is gone is left out.
- The progress of players joins the view from the first plugin that imports `host:progress/read`. Counters and obtained criteria are persistent maps, so a copy for a view is small.
- `host:structures` and `host:images` take the worlds that they search and draw from the view of the call.
- Paths, senses and timers stay outside the view. A call to them asks for something: it reads only the plugin's own requests and budgets behind a lock, and what depends on the time that passed is recorded where it reaches the plugin ([ADR-0653](ADR-0653-a-recording-keeps-when-plugins-read-and-changed.md)).

## Consequences

- A component array that plugins write is copied once for each publication that is followed by a write.
- A view that a plugin keeps also keeps its component arrays. The memory limit of a kept view counts chunks only.
- Every entity has a handle from its first publication until it leaves.
