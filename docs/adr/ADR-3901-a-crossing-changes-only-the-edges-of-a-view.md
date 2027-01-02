# ADR-3901. A crossing changes only the edges of a view

## Context

A viewer that crossed a chunk border counted every chunk of its new view up and every chunk of the old one down, and the [look ahead](ADR-3713-chunks-ahead-of-moving-players-are-margins.md) did the same again. Nearly all of those counts went up and down again, and the cost grew with the area of the view.

## Decision

- A view is a square, and each generation step reads a square, so the status that a view needs of a chunk follows from the distance of the chunk to the view. A shape holds only the status of each ring.
- The views that viewers leave are paired with the ones that they take, when the two overlap by half. A pair changes the counts only of the chunks whose status differs, found by walking the edges of the squares. Of the other chunks, only those that wait for a step are queued again. A view with no pair is counted whole.
- A request for the writing steps keeps the corner of the whole view ([ADR-2774](ADR-2774-tickets-added-together-are-one-request.md)), so the same walk makes the same chunks.

## Consequences

A step of one chunk costs what the side of the view is, and also the chunks that still wait for a step, as their place in the queue follows the nearest viewer. The pairing is a choice of cost only: any pairing gives the same counts.
