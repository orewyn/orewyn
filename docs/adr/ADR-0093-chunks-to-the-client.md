# ADR-0093. The kernel queues neutral chunks and the edge paces them

## Context

The kernel knows no Java packet ([ADR-0005](ADR-0005-one-protocol-variant-behind-the-edge.md)), and the edge knows no chunk loading.

## Decision

- Each tick the kernel queues view centre, forget and chunk commands for each client with neutral chunk values, nearest first, at most 32 chunks a tick. Only chunks at `full` are sent.
- The edge builds `level_chunk_with_light` by copying the paletted containers without repacking. Light sections that are all zero go in the empty masks, and unlit sections go in neither.
- The edge holds the queue and sends one batch at a time, sized by the rate in the client's `chunk_batch_received`, 9 chunks a tick before the first answer. A chunk that the kernel forgets while it waits is dropped without a packet.
