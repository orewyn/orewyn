# ADR-0635. The watcher waits for the kernel's answer

## Context

The watcher of [ADR-0061](ADR-0061-the-reload-trigger-and-reload-sets.md) stopped waiting after 10 s and kept its old picture of the plugins that run. A set that a stalled tick thread applied later made that picture wrong, so the next set could omit a removal and leave a plugin loaded without the checks across plugins.

## Decision

The watcher waits for the answer to a set until it arrives, the instance stops or the kernel is gone. After 10 s it logs a warning once.

## Consequences

While the tick loop does not run, the watcher builds no further set. Changes made in that time go into the next set, which applies after the late one.
