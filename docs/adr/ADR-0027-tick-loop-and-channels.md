# ADR-0027. Run the kernel on its own thread with bounded channels

## Context

Plugins run on a 20 TPS tick while the edge answers clients on async tasks: the edge must never block on a plugin, and a slow plugin must never disconnect a joined player.

## Decision

- The kernel runs on its own thread, one tick every 50 ms. A long tick is logged, and the loop does not try to catch up.
- The edge and the kernel talk through bounded channels, with separate ones for players and for status requests. A full status queue means the edge answers with its defaults and logs it; joined players are not affected.
- At most 256 status requests are decided in a tick; the rest wait.
- Each status request carries a one-shot reply channel. The edge waits at most one tick plus the hard deadline plus 30 ms, then answers with the defaults.

## Consequences

A status ping is answered in a tick, so it waits up to 50 ms plus the plugin time.
