# ADR-0325. A tick's packets leave in one write

## Context

The play state flushed after almost every packet, and the socket has `TCP_NODELAY`, so each packet was a system call and a segment. A crowd of 100 players who all walk took about 19,800 `write` calls a tick.

## Decision

- The play loop takes every command that waits, up to the length of the queue, queues their packets and writes them once. While it does, `Io::send` and `Io::flush` only queue, so the code of a command does not know whether it is batched.
- The kernel says where each tick begins and ends with a count in the edge link, odd while a tick runs. Packets of commands that arrive during a tick wait for its end. Packets of commands that arrive between ticks ([ADR-0582](ADR-0582-actions-apply-when-they-arrive.md)) are written at once.
- What answers the client's own packet, such as a click or a ping, and a keep-alive or a disconnect, is written at once, after what is queued before it. The order of the packets does not change.
- The count is not a command in the queue: a full queue cannot lose it, and replays and the harness see the same commands as before.

## Consequences

- A packet of the kernel that is queued early in a long tick reaches the client at the end of that tick, as in vanilla.
- A connection holds at most 64 KiB, then writes. Under ticks that follow without a gap, a packet waits for at most one tick end.
- A proxy has no tick loop: it writes once for the commands that wait together.
