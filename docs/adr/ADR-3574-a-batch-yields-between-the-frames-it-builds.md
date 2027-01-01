# ADR-3574. A chunk batch yields between the frames it builds

## Context

A batch builds and compresses up to 64 chunk frames on the connection's I/O thread, one after another. The other connections of that thread waited until the batch was complete.

## Decision

The connection yields to the runtime after each frame that it builds. A frame that another connection built costs no yield. The chunks leave the queue only when all frames of the batch are built.

## Consequences

Another connection of the thread waits for one frame at most, not for one batch. The join itself still uses the I/O threads. A blocking pool was not used: it needs owned copies of what a build reads, and a thread handover for each batch. Building ahead on other threads stays possible if the I/O threads run out of CPU.
