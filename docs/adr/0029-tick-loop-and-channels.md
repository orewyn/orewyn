# 0029. The tick loop and its channels

Status: accepted

## Context

Plugins run on a 20 TPS tick, and the edge answers clients on async tasks. The edge must never block on a plugin, and a slow plugin must never disconnect a joined player.

## Decision

- The kernel runs on its own thread (`orewyn-kernel`), one tick every 50 ms. A tick that runs long is logged, and the loop does not try to catch up.
- The edge and the kernel talk through two bounded `std::sync::mpsc` channels from `orewyn-model`: one for players (joined, left; capacity 4096) and one for status requests (capacity 256). A full status queue means the edge answers with its defaults and logs it; joined players are not affected because they use the other channel.
- The kernel drains both queues at the start of each tick. At most 256 status requests are decided in a tick; the rest wait for the next one.
- Each status request carries a one-shot reply channel. The edge waits for a reply for at most `status-wait` (one tick plus the hard deadline plus 30 ms of slack). When the wait ends, the edge answers with the defaults.
- Each tick calls each plugin that has a query, or a subscription with a request waiting, once, in plugin-ID order. The kernel applies the writes of all plugins once at the end of the tick, in plugin-ID order, then answers the edge.
- `ponytail:` plugins run one after another. Parallel calls across plugins come with region scope in the parallel regions milestone.

## Consequences

A client waits at most one tick plus the hard deadline plus slack for a status answer. A join or a leave reaches the store at the next tick, so a plugin sees a new player one tick later. The kernel thread is the only writer of the store and the handle table, so no lock is held across a plugin call.
