# ADR-0218. The kernel raises events for opening, crafting, dragging and closing

## Context

Whether a click crafts or ends a drag is known only after the kernel has worked it out, so the edge cannot raise these events from the packet.

## Decision

The kernel raises `orewyn:player/container-open`, `-craft`, `-drag` (cancellable) and `-close` (react only). It works out a click first; if it crafts or drags and a plugin watches, it changes nothing and raises the event, then carries the click out again when no plugin cancels it. A craft that makes another item by then is refused. An event that no plugin watches costs nothing and the click counts at once.

The body of the stonecutter's button click (`container_button_click`) is bounded, and the packet budget of a player counts it. A number that is no recipe of the input is ignored, and nothing of it is logged. The event queue takes at most one event per click. A click that is not allowed restores the cursor and sends the true contents.

## Consequences

A watched craft or drag happens a tick later than in vanilla.
