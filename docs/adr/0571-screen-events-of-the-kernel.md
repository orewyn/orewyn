# 0571. Events for opening, crafting, dragging and closing

Status: accepted

## Context

A plugin could cancel a click in a container, but not opening one, crafting or a drag, and it did not hear a close. Whether a click crafts or ends a drag is known only after the kernel has worked it out, so the edge cannot raise these events from the packet.

## Decision

The kernel raises `orewyn:player/container-open`, `-craft`, `-drag` (cancellable) and `-close` (react only) itself. It works out a click first; if it crafts or drags and a plugin watches, it changes nothing and raises the event, then carries the click out again when no plugin cancels it. A craft that no longer makes the same item by then is refused. An event that no plugin watches costs nothing and the click counts at once. The events the kernel raises join the queue of client actions for the next raise, so they take one more tick.

The only new packet that a client sends is the button click of a stonecutter (`container_button_click`): a window and a number. Its body is bounded with the other item packets, and the packet budget of a player counts it. A number that is no recipe of the input is ignored; nothing of it reaches a log. The event queue takes at most one event per click, so the packet budget bounds it too. A click that is not allowed restores the cursor and sends the true contents. The property test over random clicks covers that no click makes or loses an item.

## Consequences

A watched craft or drag happens a tick later than in vanilla. Plugins see and can stop what happens on real screens without reading packets.
